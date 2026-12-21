//! Progress events shared between `launcher-core` and the command layer.
//!
//! `launcher-core` knows nothing about Tauri. It reports progress through a
//! [`ProgressSink`], a cheap cloneable callback. `src-tauri` forwards those
//! updates to the webview as Tauri events.

use std::sync::Arc;
use std::time::Instant;

use serde::{Deserialize, Serialize};

/// One aggregate progress snapshot. Emitted at most ~10 times per second.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ProgressUpdate {
    pub task_id: String,
    pub label: String,
    /// Coarse stage name: "prepare", "download", "verify", "extract", "install", "done".
    pub stage: String,
    pub bytes_done: u64,
    pub bytes_total: u64,
    pub files_done: u64,
    pub files_total: u64,
    pub current_file: Option<String>,
    pub bytes_per_sec: f64,
    pub eta_secs: Option<f64>,
    /// 0.0 – 1.0 overall completion.
    pub fraction: f64,
    pub done: bool,
    pub message: Option<String>,
}

impl ProgressUpdate {
    pub fn finished(task_id: &str, label: &str) -> Self {
        Self {
            task_id: task_id.to_string(),
            label: label.to_string(),
            stage: "done".into(),
            fraction: 1.0,
            done: true,
            ..Default::default()
        }
    }
}

/// Cloneable progress callback.
#[derive(Clone)]
pub struct ProgressSink(Arc<dyn Fn(ProgressUpdate) + Send + Sync + 'static>);

impl std::fmt::Debug for ProgressSink {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("ProgressSink")
    }
}

impl ProgressSink {
    pub fn new<F>(f: F) -> Self
    where
        F: Fn(ProgressUpdate) + Send + Sync + 'static,
    {
        Self(Arc::new(f))
    }

    /// A sink that drops every update. Useful in tests and headless jobs.
    pub fn noop() -> Self {
        Self(Arc::new(|_| {}))
    }

    pub fn emit(&self, update: ProgressUpdate) {
        (self.0)(update);
    }
}

/// Stateful, throttled progress emitter for one task.
///
/// It aggregates byte and file counters and computes transfer speed and ETA
/// from a small sliding window of samples.
#[derive(Clone)]
pub struct ProgressEmitter {
    sink: ProgressSink,
    inner: Arc<std::sync::Mutex<EmitterState>>,
}

struct EmitterState {
    task_id: String,
    label: String,
    stage: String,
    bytes_done: u64,
    bytes_total: u64,
    files_done: u64,
    files_total: u64,
    current_file: Option<String>,
    message: Option<String>,
    started: Instant,
    last_emit: Option<Instant>,
    samples: std::collections::VecDeque<(Instant, u64)>,
    done: bool,
}

/// Minimum interval between two automatic emits (10 per second).
pub const EMIT_INTERVAL_MS: u128 = 100;

impl ProgressEmitter {
    pub fn new(sink: ProgressSink, task_id: impl Into<String>, label: impl Into<String>) -> Self {
        let state = EmitterState {
            task_id: task_id.into(),
            label: label.into(),
            stage: "prepare".into(),
            bytes_done: 0,
            bytes_total: 0,
            files_done: 0,
            files_total: 0,
            current_file: None,
            message: None,
            started: Instant::now(),
            last_emit: None,
            samples: std::collections::VecDeque::new(),
            done: false,
        };
        Self {
            sink,
            inner: Arc::new(std::sync::Mutex::new(state)),
        }
    }

    pub fn set_stage(&self, stage: &str) {
        self.inner.lock().unwrap().stage = stage.to_string();
        self.emit();
    }

    pub fn set_files_total(&self, total: u64) {
        self.inner.lock().unwrap().files_total = total;
    }

    pub fn set_bytes_total(&self, total: u64) {
        self.inner.lock().unwrap().bytes_total = total;
    }

    pub fn set_current_file(&self, name: Option<String>) {
        self.inner.lock().unwrap().current_file = name;
    }

    pub fn add_bytes(&self, delta: u64) {
        let mut s = self.inner.lock().unwrap();
        s.bytes_done += delta;
        let now = Instant::now();
        let done = s.bytes_done;
        s.samples.push_back((now, done));
        while let Some((t, _)) = s.samples.front() {
            if now.duration_since(*t).as_millis() > 2000 {
                s.samples.pop_front();
            } else {
                break;
            }
        }
        drop(s);
        self.emit_if_due();
    }

    /// Account for bytes of files that were skipped because they already
    /// existed with the right hash.
    pub fn skip_bytes(&self, bytes: u64) {
        let mut s = self.inner.lock().unwrap();
        s.bytes_done += bytes;
    }

    pub fn file_done(&self) {
        let mut s = self.inner.lock().unwrap();
        s.files_done += 1;
        drop(s);
        self.emit_if_due();
    }

    pub fn set_message(&self, message: Option<String>) {
        self.inner.lock().unwrap().message = message;
    }

    fn snapshot(&self, s: &mut EmitterState) -> ProgressUpdate {
        let now = Instant::now();
        let speed = match (s.samples.front(), s.samples.back()) {
            (Some((t0, b0)), Some((t1, b1))) if t1 > t0 && b1 > b0 => {
                let secs = t1.duration_since(*t0).as_secs_f64();
                if secs > 0.05 {
                    (b1 - b0) as f64 / secs
                } else {
                    0.0
                }
            }
            _ => 0.0,
        };
        let fraction = if s.bytes_total > 0 {
            (s.bytes_done as f64 / s.bytes_total as f64).clamp(0.0, 1.0)
        } else if s.files_total > 0 {
            (s.files_done as f64 / s.files_total as f64).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let remaining = s.bytes_total.saturating_sub(s.bytes_done) as f64;
        let eta = if speed > 1024.0 && remaining > 0.0 {
            Some(remaining / speed)
        } else {
            None
        };
        let elapsed_speed = {
            let elapsed = now.duration_since(s.started).as_secs_f64();
            if elapsed > 0.2 && s.bytes_done > 0 {
                Some(s.bytes_done as f64 / elapsed)
            } else {
                None
            }
        };
        ProgressUpdate {
            task_id: s.task_id.clone(),
            label: s.label.clone(),
            stage: s.stage.clone(),
            bytes_done: s.bytes_done,
            bytes_total: s.bytes_total,
            files_done: s.files_done,
            files_total: s.files_total,
            current_file: s.current_file.clone(),
            bytes_per_sec: if speed > 0.0 {
                speed
            } else {
                elapsed_speed.unwrap_or(0.0)
            },
            eta_secs: eta,
            fraction,
            done: s.done,
            message: s.message.clone(),
        }
    }

    /// Emit immediately (ignores the throttle).
    pub fn emit(&self) {
        let mut s = self.inner.lock().unwrap();
        s.last_emit = Some(Instant::now());
        let snap = self.snapshot(&mut s);
        drop(s);
        self.sink.emit(snap);
    }

    /// Emit only if at least `EMIT_INTERVAL_MS` passed since the last emit.
    pub fn emit_if_due(&self) {
        let mut s = self.inner.lock().unwrap();
        let due = match s.last_emit {
            None => true,
            Some(t) => t.elapsed().as_millis() >= EMIT_INTERVAL_MS,
        };
        if !due {
            return;
        }
        s.last_emit = Some(Instant::now());
        let snap = self.snapshot(&mut s);
        drop(s);
        self.sink.emit(snap);
    }

    /// Mark the task as done and emit a final 100% update.
    pub fn finish(&self) {
        let mut s = self.inner.lock().unwrap();
        s.done = true;
        s.stage = "done".into();
        s.fraction_force_full();
        s.last_emit = Some(Instant::now());
        let mut snap = self.snapshot(&mut s);
        snap.fraction = 1.0;
        snap.done = true;
        drop(s);
        self.sink.emit(snap);
    }
}

impl EmitterState {
    fn fraction_force_full(&mut self) {
        if self.bytes_total == 0 {
            self.bytes_total = self.bytes_done;
        }
        if self.files_total == 0 {
            self.files_total = self.files_done;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn emitter_reports_fraction_and_done() {
        let updates = Arc::new(std::sync::Mutex::new(Vec::new()));
        let sink = {
            let updates = updates.clone();
            ProgressSink::new(move |u| updates.lock().unwrap().push(u))
        };
        let em = ProgressEmitter::new(sink, "t1", "Test task");
        em.set_files_total(4);
        em.set_bytes_total(1000);
        em.add_bytes(250);
        em.file_done();
        em.add_bytes(750);
        em.finish();
        let updates = updates.lock().unwrap();
        let last = updates.last().unwrap();
        assert!(last.done);
        assert_eq!(last.bytes_done, 1000);
        assert_eq!(last.files_total, 4);
        assert_eq!(last.fraction, 1.0);
        assert_eq!(last.task_id, "t1");
    }

    #[test]
    fn emitter_is_throttled() {
        let count = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let sink = {
            let count = count.clone();
            ProgressSink::new(move |_| {
                count.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            })
        };
        let em = ProgressEmitter::new(sink, "t", "l");
        for _ in 0..100 {
            em.add_bytes(10);
        }
        // First call emits immediately; the rest are throttled inside 100 ms.
        assert!(count.load(std::sync::atomic::Ordering::SeqCst) <= 2);
    }
}
