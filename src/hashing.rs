use std::fs::File;
use std::io::{self, Read};
use std::path::Path;
use md5::Md5;
use sha1::Sha1;

pub use sha2::{Digest, Sha256};

pub const DIGEST_LEN: usize = 32;
pub const MD5_LEN: usize = 16;
pub const SHA1_LEN: usize = 20;
pub type Sha256Digest = [u8; DIGEST_LEN];

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct FileHashes {
    pub sha256: Sha256Digest,
    pub md5: [u8; MD5_LEN],
    pub sha1: [u8; SHA1_LEN],
}

impl FileHashes {
    pub fn sha256_hex(&self) -> String {
        hex(&self.sha256)
    }
    pub fn md5_hex(&self) -> String {
        hex(&self.md5)
    }
    pub fn sha1_hex(&self) -> String {
        hex(&self.sha1)
    }
}

pub fn to_hex(digest: &Sha256Digest) -> String {
    digest.iter().map(|b| format!("{:02x}", b)).collect()
}

pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{:02x}", b)).collect()
}

pub fn finish(hasher: Sha256) -> Sha256Digest {
    let mut out = [0u8; DIGEST_LEN];
    out.copy_from_slice(&hasher.finalize());
    out
}

pub fn hash_file(path: &Path, buf_size: usize) -> io::Result<Sha256Digest> {
    let mut file = File::open(path)?;
    let mut buf = vec![0u8; buf_size.max(1)];
    let mut hasher = Sha256::new();
    loop {
        let n = file.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(finish(hasher))
}

pub fn hash_file_all(path: &Path, buf_size: usize) -> io::Result<FileHashes> {
    let mut file = File::open(path)?;
    let mut buf = vec![0u8; buf_size.max(1)];
    let (mut sha256, mut md5, mut sha1) = (Sha256::new(), Md5::new(), Sha1::new());

    loop {
        let n = file.read(&mut buf)?;
        if n == 0 {
            break;
        }

        sha256.update(&buf[..n]);
        md5.update(&buf[..n]);
        sha1.update(&buf[..n]);
    }

    let mut out = FileHashes { sha256: finish(sha256), ..FileHashes::default() };
    out.md5.copy_from_slice(&md5.finalize());
    out.sha1.copy_from_slice(&sha1.finalize());

    Ok(out)
}

pub fn comparison_lines(original: &FileHashes, received: Option<&FileHashes>) -> Vec<String> {
    let row = |name: &str, o: String, r: Option<String>| match r {
        Some(r) => {
            let verdict = if o == r { "MATCH" } else { "MISMATCH" };
            format!("{name:<7} original={o} received={r} {verdict}")
        }
        None => format!("{name:<7} original={o} received=n/a UNKNOWN"),
    };

    vec![
        row("SHA-256", original.sha256_hex(), received.map(|h| h.sha256_hex())),
        row("SHA-1", original.sha1_hex(), received.map(|h| h.sha1_hex())),
        row("MD5", original.md5_hex(), received.map(|h| h.md5_hex())),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_three_hashes_match_known_vectors() {
        let dir = std::env::temp_dir().join(format!("nft-hash-{}", std::process::id()));
        std::fs::write(&dir, b"abc").unwrap();
        // tiny buffer: the digests must not depend on how the file is chunked
        let h = hash_file_all(&dir, 2).unwrap();
        std::fs::remove_file(&dir).ok();
        assert_eq!(h.sha256_hex(), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
        assert_eq!(h.md5_hex(), "900150983cd24fb0d6963f7d28e17f72");
        assert_eq!(h.sha1_hex(), "a9993e364706816aba3e25717850c26c9cd0d89d");
    }

    #[test]
    fn sha256_known_vector() {
        let mut h = Sha256::new();
        h.update(b"ab");
        h.update(b"c"); // incremental hashing gives the same result as one call
        assert_eq!(
            to_hex(&finish(h)),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }
}
