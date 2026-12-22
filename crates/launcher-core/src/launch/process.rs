//! Spawning the game process and streaming its console output.

use std::path::Path;
use std::process::Stdio;
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use tokio::io::{AsyncBufReadExt, AsyncRead};
use tokio::process::{Child, Command};

use crate::error::{LauncherError, Result};

/// One line of game output.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ConsoleLine {
    /// "stdout" or "stderr".
    pub stream: String,
    pub line: String,
    pub timestamp_ms: i64,
}

pub type ConsoleSink = Arc<dyn Fn(ConsoleLine) + Send + Sync>;

/// Keep at most this much recent output in memory for crash analysis.
const OUTPUT_BUFFER_LIMIT: usize = 512 * 1024;
const OUTPUT_BUFFER_KEEP: usize = 256 * 1024;

/// A running game process.
pub struct GameProcess {
    pub pid: Option<u32>,
    /// Command line with secrets redacted. Safe to show in logs and the UI.
    pub command_preview: String,
    pub started: Instant,
    /// Recent combined stdout+stderr (bounded).
    output: Arc<Mutex<String>>,
    child: Child,
    readers: Vec<tokio::task::JoinHandle<()>>,
}

impl GameProcess {
    pub fn id(&self) -> Option<u32> {
        self.pid
    }

    /// Recent combined output, for crash analysis.
    pub fn output_text(&self) -> String {
        self.output.lock().unwrap().clone()
    }

    /// Wait for the process to exit and for the console readers to drain.
    pub async fn wait(&mut self) -> Result<std::process::ExitStatus> {
        let status = self.child.wait().await?;
        for reader in self.readers.drain(..) {
            let _ = tokio::time::timeout(Duration::from_secs(3), reader).await;
        }
        Ok(status)
    }

    /// Non-blocking poll for exit.
    pub async fn try_wait(&mut self) -> Result<Option<std::process::ExitStatus>> {
        Ok(self.child.try_wait()?)
    }

    /// Ask the process to stop (SIGKILL on Unix, TerminateProcess on Windows).
    pub async fn kill(&mut self) -> Result<()> {
        self.child
            .kill()
            .await
            .map_err(|e| LauncherError::Other(format!("could not stop the game: {e}")))?;
        Ok(())
    }
}

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

/// A game the OS started for us (Bedrock Store app). There is no child process
/// handle: Windows activates the package and reports a process id.
pub struct ActivatedProcess {
    pub pid: Option<u32>,
    /// What was started, safe to show in logs and the UI.
    pub command_preview: String,
    pub started: Instant,
}

/// A running game, whether spawned by Lapis or activated through the OS.
pub enum GameHandle {
    Child(Box<GameProcess>),
    Activated(ActivatedProcess),
}

impl From<GameProcess> for GameHandle {
    fn from(process: GameProcess) -> Self {
        GameHandle::Child(Box::new(process))
    }
}

impl GameHandle {
    pub fn id(&self) -> Option<u32> {
        match self {
            GameHandle::Child(p) => p.id(),
            GameHandle::Activated(p) => p.pid,
        }
    }

    pub fn started(&self) -> Instant {
        match self {
            GameHandle::Child(p) => p.started,
            GameHandle::Activated(p) => p.started,
        }
    }

    pub fn command_preview(&self) -> &str {
        match self {
            GameHandle::Child(p) => &p.command_preview,
            GameHandle::Activated(p) => &p.command_preview,
        }
    }

    pub fn is_activated(&self) -> bool {
        matches!(self, GameHandle::Activated(_))
    }

    /// Recent output; activated games have no console pipe.
    pub fn output_text(&self) -> String {
        match self {
            GameHandle::Child(p) => p.output_text(),
            GameHandle::Activated(_) => String::new(),
        }
    }

    /// Wait for the game to exit and return its exit code when known.
    pub async fn wait(&mut self) -> Result<Option<i32>> {
        match self {
            GameHandle::Child(p) => {
                let status = p.wait().await?;
                Ok(status.code())
            }
            GameHandle::Activated(p) => {
                let Some(pid) = p.pid else { return Ok(None) };
                Ok(crate::editions::bedrock::wait_for_exit(pid).await)
            }
        }
    }

    /// Non-blocking poll for exit.
    pub async fn try_wait(&mut self) -> Result<Option<i32>> {
        match self {
            GameHandle::Child(p) => Ok(p.try_wait().await?.and_then(|s| s.code())),
            // The activation watcher is a single wait; nothing to poll cheaply.
            GameHandle::Activated(_) => Ok(None),
        }
    }

    /// Stop the game. Activated Store apps are deliberately left alone: killing
    /// a sandboxed game risks losing a world, so the user closes it instead.
    pub async fn kill(&mut self) -> Result<()> {
        match self {
            GameHandle::Child(p) => p.kill().await,
            GameHandle::Activated(_) => Ok(()),
        }
    }
}

fn spawn_reader<R: AsyncRead + Unpin + Send + 'static>(
    reader: R,
    stream: &'static str,
    console: ConsoleSink,
    output: Arc<Mutex<String>>,
) -> tokio::task::JoinHandle<()> {
    tokio::spawn(async move {
        let mut reader = tokio::io::BufReader::new(reader);
        let mut buf: Vec<u8> = Vec::with_capacity(256);
        loop {
            buf.clear();
            match reader.read_until(b'\n', &mut buf).await {
                Ok(0) => break,
                Ok(_) => {
                    while buf
                        .last()
                        .map(|b| *b == b'\n' || *b == b'\r')
                        .unwrap_or(false)
                    {
                        buf.pop();
                    }
                    let line = String::from_utf8_lossy(&buf).to_string();
                    {
                        let mut out = output.lock().unwrap();
                        out.push_str(&line);
                        out.push('\n');
                        if out.len() > OUTPUT_BUFFER_LIMIT {
                            let mut cut = out.len() - OUTPUT_BUFFER_KEEP;
                            while cut < out.len() && !out.is_char_boundary(cut) {
                                cut += 1;
                            }
                            // Prefer cutting at a line boundary.
                            if let Some(pos) = out[cut..].find('\n') {
                                cut += pos + 1;
                            }
                            out.drain(..cut);
                        }
                    }
                    console(ConsoleLine {
                        stream: stream.to_string(),
                        line,
                        timestamp_ms: now_ms(),
                    });
                }
                Err(_) => break,
            }
        }
    })
}

fn redact_args(args: &[String]) -> Vec<String> {
    let mut out = Vec::with_capacity(args.len());
    let mut redact_next = false;
    for arg in args {
        if redact_next {
            out.push("<redacted>".to_string());
            redact_next = false;
            continue;
        }
        let lower = arg.to_ascii_lowercase();
        if arg == "--accessToken" || arg == "--session" || arg == "--auth_access_token" {
            out.push(arg.clone());
            redact_next = true;
            continue;
        }
        if lower.contains("token:") || lower.contains("accesstoken=") {
            out.push("<redacted>".into());
            continue;
        }
        out.push(arg.clone());
    }
    out
}

fn quote_parts(parts: Vec<String>) -> String {
    parts
        .iter()
        .map(|p| {
            if p.contains(' ') {
                format!("\"{p}\"")
            } else {
                p.clone()
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// Build a printable command line with tokens redacted.
pub fn preview_command(
    java: &Path,
    jvm_args: &[String],
    main_class: &str,
    game_args: &[String],
) -> String {
    let mut parts = vec![java.display().to_string()];
    parts.extend(redact_args(jvm_args));
    parts.push(main_class.to_string());
    parts.extend(redact_args(game_args));
    quote_parts(parts)
}

/// Build a printable direct-executable command line with tokens redacted.
pub fn preview_program(program: &Path, args: &[String]) -> String {
    let mut parts = vec![program.display().to_string()];
    parts.extend(redact_args(args));
    quote_parts(parts)
}

fn spawn_child(
    mut cmd: Command,
    preview: String,
    console: ConsoleSink,
) -> std::io::Result<GameProcess> {
    cmd.stdin(Stdio::null());
    cmd.stdout(Stdio::piped());
    cmd.stderr(Stdio::piped());
    cmd.kill_on_drop(false);

    #[cfg(windows)]
    {
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }

    let mut child = cmd.spawn()?;
    let pid = child.id();
    let output = Arc::new(Mutex::new(String::new()));
    let mut readers = Vec::new();
    if let Some(stdout) = child.stdout.take() {
        readers.push(spawn_reader(
            stdout,
            "stdout",
            console.clone(),
            output.clone(),
        ));
    }
    if let Some(stderr) = child.stderr.take() {
        readers.push(spawn_reader(stderr, "stderr", console, output.clone()));
    }
    Ok(GameProcess {
        pid,
        command_preview: preview,
        started: Instant::now(),
        output,
        child,
        readers,
    })
}

/// Spawn the game.
///
/// `stdout` and `stderr` are streamed line by line to `console` from
/// background tasks. The child's stdin is closed.
pub fn spawn_game(
    java: &Path,
    jvm_args: &[String],
    main_class: &str,
    game_args: &[String],
    cwd: &Path,
    env: &[(String, String)],
    console: ConsoleSink,
) -> Result<GameProcess> {
    if !java.is_file() {
        return Err(LauncherError::Java(format!(
            "Java executable not found: {}",
            java.display()
        )));
    }
    let mut cmd = Command::new(java);
    cmd.args(jvm_args);
    cmd.arg(main_class);
    cmd.args(game_args);
    cmd.current_dir(cwd);
    for (k, v) in env {
        cmd.env(k, v);
    }
    let preview = preview_command(java, jvm_args, main_class, game_args);
    spawn_child(cmd, preview, console).map_err(|e| {
        LauncherError::Java(format!(
            "Could not start Java ({}): {e}. Check the Java path in settings.",
            java.display()
        ))
    })
}

/// Spawn a directly executable game (used by Horizon).
pub fn spawn_program(
    program: &Path,
    args: &[String],
    cwd: &Path,
    env: &[(String, String)],
    console: ConsoleSink,
) -> Result<GameProcess> {
    if !program.is_file() {
        return Err(LauncherError::NotFound(format!(
            "game executable not found: {}",
            program.display()
        )));
    }
    let mut cmd = Command::new(program);
    cmd.args(args);
    cmd.current_dir(cwd);
    for (k, v) in env {
        cmd.env(k, v);
    }
    let preview = preview_program(program, args);
    spawn_child(cmd, preview, console)
        .map_err(|e| LauncherError::Other(format!("Could not start {}: {e}", program.display())))
}

/// Monotonic-ish counter helper for tests: returns a unique id.
pub fn next_debug_id() -> i64 {
    static COUNTER: AtomicI64 = AtomicI64::new(1);
    COUNTER.fetch_add(1, Ordering::Relaxed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preview_redacts_tokens() {
        let args = vec![
            "--username".to_string(),
            "Steve".to_string(),
            "--accessToken".to_string(),
            "eyJhbGciOi.secret".to_string(),
            "--session".to_string(),
            "token:abc:def".to_string(),
        ];
        let preview = preview_command(Path::new("java"), &["-Xmx2G".into()], "Main", &args);
        assert!(!preview.contains("eyJhbGciOi"));
        assert!(!preview.contains("token:abc"));
        assert!(preview.contains("<redacted>"));
        assert!(preview.contains("--username Steve"));
        assert!(preview.contains("-Xmx2G"));
    }

    #[test]
    fn debug_ids_increment() {
        let a = next_debug_id();
        let b = next_debug_id();
        assert!(b > a);
    }
}
