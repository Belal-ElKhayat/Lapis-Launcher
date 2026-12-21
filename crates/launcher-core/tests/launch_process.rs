//! Process spawn tests using a real shell as a stand-in for Java, so console
//! streaming, exit codes and crash analysis are exercised end to end.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use launcher_core::error::LauncherError;
use launcher_core::launch::crash;
use launcher_core::launch::process::{preview_command, spawn_game, ConsoleLine, ConsoleSink};

fn capture() -> (ConsoleSink, Arc<Mutex<Vec<ConsoleLine>>>) {
    let lines = Arc::new(Mutex::new(Vec::new()));
    let l = lines.clone();
    let sink: ConsoleSink = Arc::new(move |line: ConsoleLine| l.lock().unwrap().push(line));
    (sink, lines)
}

#[tokio::test]
async fn missing_java_fails_with_java_error() {
    let dir = tempfile::tempdir().unwrap();
    let (sink, _) = capture();
    let err = spawn_game(
        &dir.path().join("no-such-java"),
        &[],
        "Main",
        &[],
        dir.path(),
        &[],
        sink,
    )
    .err()
    .expect("spawn must fail");
    assert!(matches!(err, LauncherError::Java(_)));
}

#[cfg(windows)]
fn shell() -> PathBuf {
    PathBuf::from(
        std::env::var("COMSPEC").unwrap_or_else(|_| r"C:\Windows\System32\cmd.exe".into()),
    )
}

#[cfg(windows)]
#[tokio::test]
async fn streams_stdout_and_clean_exit() {
    let (sink, lines) = capture();
    let dir = tempfile::tempdir().unwrap();
    let mut proc = spawn_game(
        &shell(),
        &["/C".to_string(), "echo".to_string()],
        "hello-from-game",
        &[],
        dir.path(),
        &[],
        sink,
    )
    .unwrap();
    assert!(proc.id().is_some());
    assert!(proc.command_preview.contains("hello-from-game"));
    let status = proc.wait().await.unwrap();
    assert_eq!(status.code(), Some(0));
    let lines = lines.lock().unwrap();
    assert!(
        lines
            .iter()
            .any(|l| l.stream == "stdout" && l.line.contains("hello-from-game")),
        "captured: {:?}",
        lines.iter().map(|l| l.line.clone()).collect::<Vec<_>>()
    );
    assert!(crash::analyze(status.code(), &proc.output_text()).is_none());
}

#[cfg(windows)]
#[tokio::test]
async fn captures_stderr_and_crash_exit_code() {
    let (sink, lines) = capture();
    let dir = tempfile::tempdir().unwrap();
    let mut proc = spawn_game(
        &shell(),
        &["/C".to_string()],
        "cmd",
        &[
            "/C".to_string(),
            "echo java.lang.OutOfMemoryError: Java heap space & exit 3".to_string(),
        ],
        dir.path(),
        &[],
        sink,
    )
    .unwrap();
    let status = proc.wait().await.unwrap();
    assert_eq!(status.code(), Some(3));
    let output = proc.output_text();
    assert!(output.contains("OutOfMemoryError"), "output: {output}");
    let analysis = crash::analyze(status.code(), &output).expect("crash analysis");
    assert_eq!(analysis.matched, "out-of-memory");
    assert!(!analysis.suggestions.is_empty());
    let _ = lines.lock().unwrap().len();
}

#[cfg(windows)]
#[tokio::test]
async fn kill_stops_a_running_process() {
    let (sink, _) = capture();
    let dir = tempfile::tempdir().unwrap();
    let mut proc = spawn_game(
        &shell(),
        &["/C".to_string()],
        "ping",
        &["-n".to_string(), "30".to_string(), "127.0.0.1".to_string()],
        dir.path(),
        &[],
        sink,
    )
    .unwrap();
    proc.kill().await.unwrap();
    let status = proc.wait().await.unwrap();
    assert!(!status.success());
}

#[cfg(not(windows))]
#[tokio::test]
async fn streams_stdout_and_clean_exit() {
    let (sink, lines) = capture();
    let dir = tempfile::tempdir().unwrap();
    let mut proc = spawn_game(
        &PathBuf::from("/bin/sh"),
        &["-c".to_string(), "echo hello-from-game".to_string()],
        "sh",
        &[],
        dir.path(),
        &[],
        sink,
    )
    .unwrap();
    assert!(proc.id().is_some());
    let status = proc.wait().await.unwrap();
    assert_eq!(status.code(), Some(0));
    let lines = lines.lock().unwrap();
    assert!(
        lines
            .iter()
            .any(|l| l.stream == "stdout" && l.line.contains("hello-from-game")),
        "captured: {:?}",
        lines.iter().map(|l| l.line.clone()).collect::<Vec<_>>()
    );
    assert!(crash::analyze(status.code(), &proc.output_text()).is_none());
}

#[cfg(not(windows))]
#[tokio::test]
async fn captures_stderr_and_crash_exit_code() {
    let (sink, _) = capture();
    let dir = tempfile::tempdir().unwrap();
    let mut proc = spawn_game(
        &PathBuf::from("/bin/sh"),
        &["-c".to_string()],
        "echo java.lang.OutOfMemoryError: Java heap space >&2; exit 3",
        &[],
        dir.path(),
        &[],
        sink,
    )
    .unwrap();
    let status = proc.wait().await.unwrap();
    assert_eq!(status.code(), Some(3));
    let output = proc.output_text();
    assert!(output.contains("OutOfMemoryError"));
    let analysis = crash::analyze(status.code(), &output).expect("crash analysis");
    assert_eq!(analysis.matched, "out-of-memory");
}

#[cfg(not(windows))]
#[tokio::test]
async fn kill_stops_a_running_process() {
    let (sink, _) = capture();
    let dir = tempfile::tempdir().unwrap();
    let mut proc = spawn_game(
        &PathBuf::from("/bin/sh"),
        &["-c".to_string(), "sleep".to_string()],
        "30",
        &[],
        dir.path(),
        &[],
        sink,
    )
    .unwrap();
    proc.kill().await.unwrap();
    let status = proc.wait().await.unwrap();
    assert!(!status.success());
}

#[test]
fn preview_is_redacted() {
    let preview = preview_command(
        &PathBuf::from("java"),
        &["-Xmx2G".into()],
        "net.minecraft.client.main.Main",
        &[
            "--username".into(),
            "Steve".into(),
            "--accessToken".into(),
            "secret-token".into(),
        ],
    );
    assert!(!preview.contains("secret-token"));
    assert!(preview.contains("<redacted>"));
    assert!(preview.contains("net.minecraft.client.main.Main"));
}
