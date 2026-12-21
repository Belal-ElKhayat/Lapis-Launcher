//! Integration tests for the download queue against a local HTTP test server.

use std::net::SocketAddr;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use launcher_core::download::queue::{DownloadItem, DownloadOptions, DownloadQueue};
use launcher_core::download::verify::{hash_bytes, HashAlgo};
use launcher_core::error::LauncherError;
use launcher_core::events::{ProgressSink, ProgressUpdate};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio_util::sync::CancellationToken;

#[derive(Clone)]
struct TestServer {
    addr: SocketAddr,
    hits: Arc<AtomicUsize>,
    ranges: Arc<Mutex<Vec<String>>>,
    body_len: usize,
}

impl TestServer {
    fn url(&self) -> String {
        format!("http://{}/file.bin", self.addr)
    }
}

async fn spawn_server(body: Vec<u8>, fail_first: usize) -> TestServer {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let hits = Arc::new(AtomicUsize::new(0));
    let ranges = Arc::new(Mutex::new(Vec::new()));
    let body = Arc::new(body);
    let body_len = body.len();
    let (hits2, ranges2) = (hits.clone(), ranges.clone());
    tokio::spawn(async move {
        loop {
            let Ok((mut socket, _)) = listener.accept().await else {
                break;
            };
            let body = body.clone();
            let hits = hits2.clone();
            let ranges = ranges2.clone();
            tokio::spawn(async move {
                let mut buf = vec![0u8; 16384];
                let n = socket.read(&mut buf).await.unwrap_or(0);
                let req = String::from_utf8_lossy(&buf[..n]).to_string();
                let count = hits.fetch_add(1, Ordering::SeqCst);
                let range = req.lines().find_map(|l| {
                    let lower = l.to_ascii_lowercase();
                    let rest = lower.strip_prefix("range: bytes=")?;
                    let start = rest.trim().trim_end_matches('-');
                    start.parse::<usize>().ok()
                });
                ranges.lock().unwrap().push(
                    range
                        .map(|r| r.to_string())
                        .unwrap_or_else(|| "none".into()),
                );
                if count < fail_first {
                    let _ = socket
                        .write_all(b"HTTP/1.1 500 Internal Server Error\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")
                        .await;
                    return;
                }
                match range {
                    Some(start) if start < body.len() => {
                        let slice = &body[start..];
                        let head = format!(
                            "HTTP/1.1 206 Partial Content\r\nContent-Length: {}\r\nAccept-Ranges: bytes\r\nConnection: close\r\n\r\n",
                            slice.len()
                        );
                        let _ = socket.write_all(head.as_bytes()).await;
                        let _ = socket.write_all(slice).await;
                    }
                    Some(_) => {
                        let _ = socket
                            .write_all(b"HTTP/1.1 416 Range Not Satisfiable\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")
                            .await;
                    }
                    None => {
                        let head = format!(
                            "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nAccept-Ranges: bytes\r\nConnection: close\r\n\r\n",
                            body.len()
                        );
                        let _ = socket.write_all(head.as_bytes()).await;
                        let _ = socket.write_all(&body).await;
                    }
                }
            });
        }
    });
    TestServer {
        addr,
        hits,
        ranges,
        body_len,
    }
}

fn queue() -> DownloadQueue {
    let client = reqwest::Client::builder()
        .no_proxy()
        .connect_timeout(Duration::from_secs(5))
        .build()
        .unwrap();
    DownloadQueue::with_client(client)
}

fn payload(len: usize) -> Vec<u8> {
    (0..len).map(|i| ((i * 31 + 7) % 251) as u8).collect()
}

fn fast_opts() -> DownloadOptions {
    DownloadOptions {
        concurrency: 4,
        retries: 3,
        retry_base_delay: Duration::from_millis(10),
    }
}

fn capture() -> (ProgressSink, Arc<Mutex<Vec<ProgressUpdate>>>) {
    let updates = Arc::new(Mutex::new(Vec::new()));
    let u = updates.clone();
    let sink = ProgressSink::new(move |p| u.lock().unwrap().push(p));
    (sink, updates)
}

#[tokio::test]
async fn downloads_verifies_and_reports_progress() {
    let body = payload(200_000);
    let server = spawn_server(body.clone(), 0).await;
    let dir = tempfile::tempdir().unwrap();
    let dest = dir.path().join("nested/dir/file.bin");
    let sha1 = hash_bytes(&body, HashAlgo::Sha1);
    let item = DownloadItem::new(server.url(), dest.clone())
        .sha1(sha1.clone())
        .sha256(hash_bytes(&body, HashAlgo::Sha256))
        .size(Some(body.len() as u64))
        .label("test file");
    let (sink, updates) = capture();
    let summary = queue()
        .run(
            vec![item],
            fast_opts(),
            sink,
            "task-1",
            "Test download",
            CancellationToken::new(),
        )
        .await
        .unwrap();
    assert_eq!(summary.downloaded, 1);
    assert_eq!(summary.skipped, 0);
    assert_eq!(summary.bytes_downloaded, body.len() as u64);
    assert_eq!(std::fs::read(&dest).unwrap(), body);
    assert!(!dir.path().join("nested/dir/file.bin.part").exists());
    let updates = updates.lock().unwrap();
    let last = updates.last().unwrap();
    assert!(last.done);
    assert_eq!(last.bytes_done, body.len() as u64);
    assert_eq!(last.files_done, 1);
    assert_eq!(last.task_id, "task-1");
    assert_eq!(last.fraction, 1.0);
}

#[tokio::test]
async fn skips_existing_file_with_matching_hash() {
    let body = payload(50_000);
    let server = spawn_server(body.clone(), 0).await;
    let dir = tempfile::tempdir().unwrap();
    let dest = dir.path().join("file.bin");
    let make_item = || {
        DownloadItem::new(server.url(), dest.clone())
            .sha1(hash_bytes(&body, HashAlgo::Sha1))
            .size(Some(body.len() as u64))
    };
    let first = queue()
        .run(
            vec![make_item()],
            fast_opts(),
            ProgressSink::noop(),
            "t",
            "l",
            CancellationToken::new(),
        )
        .await
        .unwrap();
    assert_eq!(first.downloaded, 1);
    let hits_after_first = server.hits.load(Ordering::SeqCst);
    let second = queue()
        .run(
            vec![make_item()],
            fast_opts(),
            ProgressSink::noop(),
            "t",
            "l",
            CancellationToken::new(),
        )
        .await
        .unwrap();
    assert_eq!(second.downloaded, 0);
    assert_eq!(second.skipped, 1);
    assert_eq!(server.hits.load(Ordering::SeqCst), hits_after_first);

    // Corrupt the existing file: it must be re-downloaded and fixed.
    std::fs::write(&dest, b"corrupted").unwrap();
    let third = queue()
        .run(
            vec![make_item()],
            fast_opts(),
            ProgressSink::noop(),
            "t",
            "l",
            CancellationToken::new(),
        )
        .await
        .unwrap();
    assert_eq!(third.downloaded, 1);
    assert_eq!(std::fs::read(&dest).unwrap(), body);
}

#[tokio::test]
async fn trusted_size_skips_hashing_content_addressed_files() {
    let body = payload(40_000);
    let server = spawn_server(body.clone(), 0).await;
    let dir = tempfile::tempdir().unwrap();
    let dest = dir.path().join("file.bin");
    // Same size but wrong content: a real hash check would reject it.
    let mut wrong = body.clone();
    wrong[0] ^= 0xff;
    std::fs::write(&dest, &wrong).unwrap();

    let trusted = DownloadItem::new(server.url(), dest.clone())
        .sha1(hash_bytes(&body, HashAlgo::Sha1))
        .size(Some(body.len() as u64))
        .trust_size();
    let summary = queue()
        .run(
            vec![trusted],
            fast_opts(),
            ProgressSink::noop(),
            "t",
            "l",
            CancellationToken::new(),
        )
        .await
        .unwrap();
    assert_eq!(summary.skipped, 1);
    assert_eq!(server.hits.load(Ordering::SeqCst), 0);
    // The size fast path deliberately trusts the content-addressed path.
    assert_eq!(std::fs::read(&dest).unwrap(), wrong);

    // Without the flag the same file is hashed, rejected and re-downloaded.
    let strict = DownloadItem::new(server.url(), dest.clone())
        .sha1(hash_bytes(&body, HashAlgo::Sha1))
        .size(Some(body.len() as u64));
    let summary = queue()
        .run(
            vec![strict],
            fast_opts(),
            ProgressSink::noop(),
            "t",
            "l",
            CancellationToken::new(),
        )
        .await
        .unwrap();
    assert_eq!(summary.downloaded, 1);
    assert_eq!(std::fs::read(&dest).unwrap(), body);
}

#[tokio::test]
async fn resumes_partial_download_with_range() {
    let body = payload(120_000);
    let server = spawn_server(body.clone(), 0).await;
    let dir = tempfile::tempdir().unwrap();
    let dest = dir.path().join("file.bin");
    let part = dir.path().join("file.bin.part");
    std::fs::write(&part, &body[..40_000]).unwrap();
    let item = DownloadItem::new(server.url(), dest.clone())
        .sha1(hash_bytes(&body, HashAlgo::Sha1))
        .size(Some(body.len() as u64));
    let summary = queue()
        .run(
            vec![item],
            fast_opts(),
            ProgressSink::noop(),
            "t",
            "l",
            CancellationToken::new(),
        )
        .await
        .unwrap();
    assert_eq!(summary.downloaded, 1);
    assert_eq!(summary.bytes_downloaded, 80_000);
    assert_eq!(std::fs::read(&dest).unwrap(), body);
    let ranges = server.ranges.lock().unwrap().clone();
    assert_eq!(ranges, vec!["40000".to_string()]);
}

#[tokio::test]
async fn retries_server_errors_with_backoff() {
    let body = payload(20_000);
    let server = spawn_server(body.clone(), 2).await; // first two attempts fail with 500
    let dir = tempfile::tempdir().unwrap();
    let dest = dir.path().join("file.bin");
    let item =
        DownloadItem::new(server.url(), dest.clone()).sha1(hash_bytes(&body, HashAlgo::Sha1));
    let summary = queue()
        .run(
            vec![item],
            fast_opts(),
            ProgressSink::noop(),
            "t",
            "Retry test",
            CancellationToken::new(),
        )
        .await
        .unwrap();
    assert_eq!(summary.downloaded, 1);
    assert_eq!(server.hits.load(Ordering::SeqCst), 3);
    assert_eq!(std::fs::read(&dest).unwrap(), body);
}

#[tokio::test]
async fn fails_after_retries_are_exhausted() {
    let server = spawn_server(payload(1_000), 10).await;
    let dir = tempfile::tempdir().unwrap();
    let dest = dir.path().join("file.bin");
    let item = DownloadItem::new(server.url(), dest.clone());
    let err = queue()
        .run(
            vec![item],
            fast_opts(),
            ProgressSink::noop(),
            "t",
            "l",
            CancellationToken::new(),
        )
        .await
        .unwrap_err();
    assert!(matches!(err, LauncherError::HttpStatus { status: 500, .. }));
    assert!(!dest.exists());
}

#[tokio::test]
async fn hash_mismatch_is_rejected() {
    let server = spawn_server(payload(5_000), 0).await;
    let dir = tempfile::tempdir().unwrap();
    let dest = dir.path().join("file.bin");
    let item = DownloadItem::new(server.url(), dest.clone()).sha1("0".repeat(40));
    let err = queue()
        .run(
            vec![item],
            fast_opts(),
            ProgressSink::noop(),
            "t",
            "l",
            CancellationToken::new(),
        )
        .await
        .unwrap_err();
    assert!(matches!(err, LauncherError::HashMismatch { .. }));
    assert!(!dest.exists());
    assert!(!dir.path().join("file.bin.part").exists());
}

#[tokio::test]
async fn cancelled_token_stops_immediately() {
    let server = spawn_server(payload(1_000), 0).await;
    let dir = tempfile::tempdir().unwrap();
    let dest = dir.path().join("file.bin");
    let item = DownloadItem::new(server.url(), dest.clone());
    let token = CancellationToken::new();
    token.cancel();
    let err = queue()
        .run(
            vec![item],
            fast_opts(),
            ProgressSink::noop(),
            "t",
            "l",
            token,
        )
        .await
        .unwrap_err();
    assert!(matches!(err, LauncherError::Cancelled));
    assert_eq!(server.hits.load(Ordering::SeqCst), 0);
    assert!(!dest.exists());
}

#[tokio::test]
async fn downloads_many_items_with_bounded_concurrency() {
    let body = payload(30_000);
    let server = spawn_server(body.clone(), 0).await;
    let dir = tempfile::tempdir().unwrap();
    let sha1 = hash_bytes(&body, HashAlgo::Sha1);
    let items: Vec<DownloadItem> = (0..12)
        .map(|i| {
            DownloadItem::new(server.url(), dir.path().join(format!("f{i}.bin")))
                .sha1(sha1.clone())
                .size(Some(body.len() as u64))
        })
        .collect();
    let opts = DownloadOptions {
        concurrency: 3,
        ..fast_opts()
    };
    let summary = queue()
        .run(
            items,
            opts,
            ProgressSink::noop(),
            "many",
            "Many files",
            CancellationToken::new(),
        )
        .await
        .unwrap();
    assert_eq!(summary.downloaded, 12);
    assert_eq!(server.hits.load(Ordering::SeqCst), 12);
    for i in 0..12 {
        assert_eq!(
            std::fs::read(dir.path().join(format!("f{i}.bin"))).unwrap(),
            body
        );
    }
    // server body length is stable across requests
    assert_eq!(server.body_len, body.len());
}
