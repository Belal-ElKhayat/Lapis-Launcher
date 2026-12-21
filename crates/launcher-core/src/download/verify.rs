//! File hashing and verification helpers.

use std::fs::File;
use std::io::{BufReader, Read};
use std::path::Path;

use md5::Md5;
use sha1::Sha1;
use sha2::{Digest, Sha256, Sha512};

use crate::error::{LauncherError, Result};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HashAlgo {
    Md5,
    Sha1,
    Sha256,
    Sha512,
}

impl HashAlgo {
    pub fn name(self) -> &'static str {
        match self {
            HashAlgo::Md5 => "md5",
            HashAlgo::Sha1 => "sha1",
            HashAlgo::Sha256 => "sha256",
            HashAlgo::Sha512 => "sha512",
        }
    }
}

fn digest_reader<D: Digest + Default, R: Read>(mut reader: R) -> Result<String> {
    let mut hasher = D::default();
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = reader.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hex::encode(hasher.finalize()))
}

/// Hash a file on disk. Blocking: call from `spawn_blocking` in async code.
pub fn hash_file(path: &Path, algo: HashAlgo) -> Result<String> {
    let file = File::open(path)?;
    let reader = BufReader::new(file);
    match algo {
        HashAlgo::Md5 => digest_reader::<Md5, _>(reader),
        HashAlgo::Sha1 => digest_reader::<Sha1, _>(reader),
        HashAlgo::Sha256 => digest_reader::<Sha256, _>(reader),
        HashAlgo::Sha512 => digest_reader::<Sha512, _>(reader),
    }
}

/// Hash an in-memory buffer.
pub fn hash_bytes(data: &[u8], algo: HashAlgo) -> String {
    match algo {
        HashAlgo::Md5 => hex::encode(Md5::digest(data)),
        HashAlgo::Sha1 => hex::encode(Sha1::digest(data)),
        HashAlgo::Sha256 => hex::encode(Sha256::digest(data)),
        HashAlgo::Sha512 => hex::encode(Sha512::digest(data)),
    }
}

pub fn sha1_bytes(data: &[u8]) -> String {
    hash_bytes(data, HashAlgo::Sha1)
}

pub fn sha256_file(path: &Path) -> Result<String> {
    hash_file(path, HashAlgo::Sha256)
}

/// True when the file exists and its hash equals `expected` (case-insensitive).
pub fn verify_file(path: &Path, algo: HashAlgo, expected: &str) -> bool {
    if !path.is_file() {
        return false;
    }
    match hash_file(path, algo) {
        Ok(actual) => actual.eq_ignore_ascii_case(expected),
        Err(_) => false,
    }
}

/// Verify every expected hash; returns the first mismatch as an error.
pub fn verify_hashes(path: &Path, expected: &[(HashAlgo, &str)]) -> Result<()> {
    for (algo, want) in expected {
        if want.is_empty() {
            continue;
        }
        let got = hash_file(path, *algo)?;
        if !got.eq_ignore_ascii_case(want) {
            return Err(LauncherError::HashMismatch {
                path: path.display().to_string(),
                expected: format!("{}:{}", algo.name(), want),
                actual: got,
            });
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_hashes_of_abc() {
        assert_eq!(
            hash_bytes(b"abc", HashAlgo::Md5),
            "900150983cd24fb0d6963f7d28e17f72"
        );
        assert_eq!(
            hash_bytes(b"abc", HashAlgo::Sha1),
            "a9993e364706816aba3e25717850c26c9cd0d89d"
        );
        assert_eq!(
            hash_bytes(b"abc", HashAlgo::Sha256),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert_eq!(
            hash_bytes(b"abc", HashAlgo::Sha512),
            "ddaf35a193617abacc417349ae20413112e6fa4e89a97ea20a9eeee64b55d39a2192992a274fc1a836ba3c23a3feebbd454d4423643ce80e2a9ac94fa54ca49f"
        );
    }

    #[test]
    fn hash_file_matches_bytes() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("data.bin");
        let payload = vec![7u8; 200_000];
        std::fs::write(&path, &payload).unwrap();
        assert_eq!(
            hash_file(&path, HashAlgo::Sha256).unwrap(),
            hash_bytes(&payload, HashAlgo::Sha256)
        );
        assert!(verify_file(
            &path,
            HashAlgo::Sha256,
            &hash_bytes(&payload, HashAlgo::Sha256).to_uppercase()
        ));
        assert!(!verify_file(&path, HashAlgo::Sha256, "deadbeef"));
        assert!(!verify_file(
            &dir.path().join("missing"),
            HashAlgo::Sha1,
            "x"
        ));
    }

    #[test]
    fn verify_hashes_reports_mismatch() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.txt");
        std::fs::write(&path, b"abc").unwrap();
        let good = sha1_bytes(b"abc");
        assert!(verify_hashes(&path, &[(HashAlgo::Sha1, &good)]).is_ok());
        let err = verify_hashes(&path, &[(HashAlgo::Sha1, "0000")]).unwrap_err();
        assert!(matches!(err, LauncherError::HashMismatch { .. }));
    }
}
