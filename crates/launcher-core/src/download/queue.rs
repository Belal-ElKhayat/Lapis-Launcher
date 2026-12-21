//! Bounded-concurrency download queue with resume, retries, verification,
//! atomic writes and throttled aggregate progress.

use std::path::{Path, PathBuf};
use std::time::Duration;

use futures::StreamExt;
use rand::Rng;
use tokio::io::AsyncWriteExt;
use tokio_util::sync::CancellationToken;

use crate::brand::user_agent;
use crate::download::progress::{ProgressEmitter, ProgressSink};
use crate::download::verify::{hash_file, HashAlgo};
use crate::error::{LauncherError, Result};

#[derive(Clone, Debug)]
pub struct DownloadItem {
    pub url: String,
    pub dest: PathBuf,
    pub sha1: Option<String>,
    pub sha256: Option<String>,
    pub sha512: Option<String>,
    pub size: Option<u64>,
    /// Label shown in the UI; defaults to the file name.
    pub label: Option<String>,
    /// Skip re-hashing an existing file when its size matches. Only for
    /// content-addressed files, where the path already encodes the hash.
    pub trust_size: bool,
}

impl DownloadItem {
    pub fn new(url: impl Into<String>, dest: impl Into<PathBuf>) -> Self {
        Self {
            url: url.into(),
            dest: dest.into(),
            sha1: None,
            sha256: None,
            sha512: None,
            size: None,
            label: None,
            trust_size: false,
        }
    }

    /// Trust an existing file whose size matches instead of re-hashing it.
    /// Intended for content-addressed files (the destination path contains the
    /// expected hash), so repeated launches do not re-read the whole cache.
    pub fn trust_size(mut self) -> Self {
        self.trust_size = true;
        self
    }

    pub fn sha1(mut self, sha1: impl Into<String>) -> Self {
        let s = sha1.into();
        if !s.is_empty() {
            self.sha1 = Some(s);
        }
        self
    }

    pub fn sha256(mut self, sha256: impl Into<String>) -> Self {
        let s = sha256.into();
        if !s.is_empty() {
            self.sha256 = Some(s);
        }
        self
    }

    pub fn sha512(mut self, sha512: impl Into<String>) -> Self {
        let s = sha512.into();
        if !s.is_empty() {
            self.sha512 = Some(s);
        }
        self
    }

    pub fn size(mut self, size: Option<u64>) -> Self {
        self.size = size;
        self
    }

    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    fn expected_hashes(&self) -> Vec<(HashAlgo, &str)> {
        let mut out = Vec::new();
        if let Some(s) = &self.sha1 {
            out.push((HashAlgo::Sha1, s.as_str()));
        }
        if let Some(s) = &self.sha256 {
            out.push((HashAlgo::Sha256, s.as_str()));
        }
        if let Some(s) = &self.sha512 {
            out.push((HashAlgo::Sha512, s.as_str()));
        }
        out
    }

    fn display_name(&self) -> String {
        if let Some(l) = &self.label {
            return l.clone();
        }
        self.dest
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| self.url.clone())
    }
}

#[derive(Clone, Debug)]
pub struct DownloadOptions {
    pub concurrency: usize,
    pub retries: u32,
    pub retry_base_delay: Duration,
}

impl Default for DownloadOptions {
    fn default() -> Self {
        Self {
            concurrency: 12,
            retries: 3,
            retry_base_delay: Duration::from_millis(300),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DownloadSummary {
    pub downloaded: usize,
    pub skipped: usize,
    pub bytes_downloaded: u64,
}

pub struct DownloadQueue {
    client: reqwest::Client,
}

enum Attempt {
    Written,
    /// Server rejected our resume offset; restart the file from zero.
    Restart,
}

impl DownloadQueue {
    /// Production queue: HTTPS only, rustls, descriptive user agent.
    pub fn new() -> Result<Self> {
        let client = reqwest::Client::builder()
            .user_agent(user_agent())
            .connect_timeout(Duration::from_secs(20))
            .https_only(true)
            .build()
            .map_err(|e| LauncherError::Network(e.to_string()))?;
        Ok(Self { client })
    }

    /// Queue using a caller-provided client (used by tests with local HTTP).
    pub fn with_client(client: reqwest::Client) -> Self {
        Self { client }
    }

    /// Download all `items`, skipping files that already exist with the
    /// expected hash (or, without hashes, the expected size).
    pub async fn run(
        &self,
        items: Vec<DownloadItem>,
        opts: DownloadOptions,
        progress: ProgressSink,
        task_id: &str,
        label: &str,
        cancel: CancellationToken,
    ) -> Result<DownloadSummary> {
        let emitter = ProgressEmitter::new(progress, task_id, label);
        emitter.set_stage("download");
        emitter.set_files_total(items.len() as u64);
        let bytes_total: u64 = items.iter().filter_map(|i| i.size).sum();
        emitter.set_bytes_total(bytes_total);

        // Background ticker keeps progress smooth even while large files are
        // streaming (writes call emit_if_due, but a stalled tick is visible).
        let stop = CancellationToken::new();
        let ticker = {
            let emitter = emitter.clone();
            let stop = stop.clone();
            tokio::spawn(async move {
                loop {
                    tokio::select! {
                        _ = stop.cancelled() => break,
                        _ = tokio::time::sleep(Duration::from_millis(50)) => emitter.emit_if_due(),
                    }
                }
            })
        };

        let concurrency = opts.concurrency.clamp(1, 32);
        let mut summary = DownloadSummary::default();
        let mut stream = futures::stream::iter(
            items
                .into_iter()
                .map(|item| self.download_one(item, &opts, &emitter, &cancel)),
        )
        .buffer_unordered(concurrency);

        let result: Result<()> = async {
            while let Some(res) = stream.next().await {
                match res? {
                    (true, bytes) => {
                        summary.downloaded += 1;
                        summary.bytes_downloaded += bytes;
                    }
                    (false, _) => summary.skipped += 1,
                }
            }
            Ok(())
        }
        .await;

        stop.cancel();
        let _ = ticker.await;
        match result {
            Ok(()) => {
                emitter.finish();
                Ok(summary)
            }
            Err(e) => Err(e),
        }
    }

    /// Returns (downloaded?, bytes transferred).
    #[allow(unused_assignments)]
    async fn download_one(
        &self,
        item: DownloadItem,
        opts: &DownloadOptions,
        emitter: &ProgressEmitter,
        cancel: &CancellationToken,
    ) -> Result<(bool, u64)> {
        if cancel.is_cancelled() {
            return Err(LauncherError::Cancelled);
        }
        let expected = item.expected_hashes();
        if item.dest.is_file() {
            let size_matches = item.trust_size
                && item.size.is_some()
                && std::fs::metadata(&item.dest)
                    .map(|m| Some(m.len()) == item.size)
                    .unwrap_or(false);
            let already_ok = if size_matches {
                true
            } else if !expected.is_empty() {
                let owned: Vec<(HashAlgo, String)> =
                    expected.iter().map(|(a, h)| (*a, h.to_string())).collect();
                let dest = item.dest.clone();
                tokio::task::spawn_blocking(move || {
                    owned.iter().all(|(algo, want)| {
                        crate::download::verify::verify_file(&dest, *algo, want)
                    })
                })
                .await
                .unwrap_or(false)
            } else if let Some(size) = item.size {
                std::fs::metadata(&item.dest)
                    .map(|m| m.len() == size)
                    .unwrap_or(false)
            } else {
                false
            };
            if already_ok {
                let len = std::fs::metadata(&item.dest).map(|m| m.len()).unwrap_or(0);
                emitter.skip_bytes(item.size.unwrap_or(len));
                emitter.file_done();
                return Ok((false, 0));
            }
        }

        if let Some(parent) = item.dest.parent() {
            tokio::fs::create_dir_all(parent).await?;
        }
        let part = part_path(&item.dest);
        emitter.set_current_file(Some(item.display_name()));

        let mut total_written: u64 = 0;
        let mut last_err: Option<LauncherError> = None;
        let mut attempt_no: u32 = 0;
        loop {
            if cancel.is_cancelled() {
                return Err(LauncherError::Cancelled);
            }
            match self
                .attempt(&item, &part, &expected, opts, emitter, cancel)
                .await
            {
                Ok((Attempt::Written, written)) => {
                    total_written += written;
                    // Replace atomically. Windows refuses to rename over an existing file.
                    if item.dest.exists() {
                        let _ = tokio::fs::remove_file(&item.dest).await;
                    }
                    tokio::fs::rename(&part, &item.dest).await?;
                    emitter.file_done();
                    return Ok((true, total_written));
                }
                Ok((Attempt::Restart, written)) => {
                    total_written += written;
                    last_err = None;
                    // server asked us to restart: loop again without consuming a retry
                    continue;
                }
                Err(e) => {
                    if matches!(e, LauncherError::Cancelled) {
                        return Err(e);
                    }
                    let retryable = is_retryable(&e);
                    last_err = Some(e);
                    attempt_no += 1;
                    if !retryable || attempt_no > opts.retries {
                        break;
                    }
                    let backoff = opts.retry_base_delay * 2u32.pow(attempt_no.min(6) - 1);
                    let jitter = rand::thread_rng().gen_range(0..=backoff.as_millis() as u64 / 4);
                    let delay = backoff + Duration::from_millis(jitter);
                    tracing::debug!(attempt = attempt_no, ?delay, "retrying download");
                    tokio::select! {
                        _ = cancel.cancelled() => return Err(LauncherError::Cancelled),
                        _ = tokio::time::sleep(delay) => {}
                    }
                }
            }
        }
        Err(last_err.unwrap_or_else(|| LauncherError::Other("download failed".into())))
    }

    async fn attempt(
        &self,
        item: &DownloadItem,
        part: &Path,
        expected: &[(HashAlgo, &str)],
        _opts: &DownloadOptions,
        emitter: &ProgressEmitter,
        cancel: &CancellationToken,
    ) -> Result<(Attempt, u64)> {
        let resume_from = tokio::fs::metadata(part)
            .await
            .map(|m| m.len())
            .unwrap_or(0);
        let mut req = self.client.get(&item.url);
        if resume_from > 0 {
            req = req.header(reqwest::header::RANGE, format!("bytes={resume_from}-"));
        }
        let resp = req
            .send()
            .await
            .map_err(|e| LauncherError::Network(format!("request to {} failed: {e}", item.url)))?;
        let status = resp.status().as_u16();
        let mut file = match status {
            200 => {
                // Full body: either a fresh download or the server ignored Range.
                tokio::fs::File::create(part).await?
            }
            206 => {
                tokio::fs::OpenOptions::new()
                    .append(true)
                    .open(part)
                    .await?
            }
            416 => {
                let _ = tokio::fs::remove_file(part).await;
                return Ok((Attempt::Restart, 0));
            }
            other => {
                return Err(LauncherError::HttpStatus {
                    status: other,
                    url: item.url.clone(),
                })
            }
        };

        let mut written: u64 = 0;
        let mut stream = resp.bytes_stream();
        loop {
            tokio::select! {
                _ = cancel.cancelled() => {
                    let _ = file.flush().await;
                    return Err(LauncherError::Cancelled);
                }
                chunk = stream.next() => {
                    match chunk {
                        Some(Ok(bytes)) => {
                            file.write_all(&bytes).await?;
                            written += bytes.len() as u64;
                            emitter.add_bytes(bytes.len() as u64);
                        }
                        Some(Err(e)) => {
                            let _ = file.flush().await;
                            return Err(LauncherError::Network(format!(
                                "connection lost while downloading {}: {e}", item.url
                            )));
                        }
                        None => break,
                    }
                }
            }
        }
        file.flush().await?;
        file.sync_all().await.ok();
        drop(file);

        // Verify before the file becomes visible under its final name.
        if !expected.is_empty() {
            let owned: Vec<(HashAlgo, String)> =
                expected.iter().map(|(a, h)| (*a, h.to_string())).collect();
            let part_owned = part.to_path_buf();
            let actual =
                tokio::task::spawn_blocking(move || -> Result<Vec<(HashAlgo, String, String)>> {
                    let mut out = Vec::new();
                    for (algo, want) in &owned {
                        out.push((*algo, want.clone(), hash_file(&part_owned, *algo)?));
                    }
                    Ok(out)
                })
                .await
                .map_err(|e| LauncherError::Other(format!("hash task failed: {e}")))??;
            for (algo, want, got) in actual {
                if !got.eq_ignore_ascii_case(&want) {
                    let _ = tokio::fs::remove_file(part).await;
                    return Err(LauncherError::HashMismatch {
                        path: item.dest.display().to_string(),
                        expected: format!("{}:{}", algo.name(), want),
                        actual: got,
                    });
                }
            }
        }
        Ok((Attempt::Written, written))
    }
}

fn part_path(dest: &Path) -> PathBuf {
    let mut os = dest.as_os_str().to_os_string();
    os.push(".part");
    PathBuf::from(os)
}

fn is_retryable(err: &LauncherError) -> bool {
    match err {
        LauncherError::Network(_) | LauncherError::Io(_) | LauncherError::HashMismatch { .. } => {
            true
        }
        LauncherError::HttpStatus { status, .. } => {
            *status == 408 || *status == 429 || *status >= 500
        }
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn retry_policy() {
        assert!(is_retryable(&LauncherError::Network("x".into())));
        assert!(is_retryable(&LauncherError::HttpStatus {
            status: 503,
            url: String::new()
        }));
        assert!(is_retryable(&LauncherError::HttpStatus {
            status: 429,
            url: String::new()
        }));
        assert!(!is_retryable(&LauncherError::HttpStatus {
            status: 404,
            url: String::new()
        }));
        assert!(!is_retryable(&LauncherError::Cancelled));
    }

    #[test]
    fn part_path_appends_suffix() {
        assert_eq!(
            part_path(Path::new("a/b.jar")),
            PathBuf::from("a/b.jar.part")
        );
        assert_eq!(part_path(Path::new("a/b")), PathBuf::from("a/b.part"));
    }
}
