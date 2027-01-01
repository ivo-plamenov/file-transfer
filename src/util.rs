use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use std::thread;
use std::fs;
use std::io::{self, Read};
use std::sync::atomic::{AtomicUsize, Ordering};

pub fn mb_per_sec(bytes: u64, secs: f64) -> f64 {
    if secs > 0.0 {
        bytes as f64 / 1_000_000.0 / secs
    } else {
        0.0
    }
}

pub fn output_path(out_dir: &Path, name: &str) -> PathBuf {
    out_dir.join(format!("received_{}", sanitize_filename(name)))
}

/// Longest name kept from a sender. File systems allow 255 bytes, and the server adds
/// "received_", a temporary ".<pid>.<n>.part" suffix or ".arrival.txt".
const MAX_STORED_NAME: usize = 200;

pub fn sanitize_filename(name: &str) -> String {
    let base = Path::new(name)
        .file_name()
        .and_then(|n| n.to_str())
        .filter(|n| !n.is_empty())
        .unwrap_or("unnamed");
    if base.len() <= MAX_STORED_NAME {
        return base.to_string();
    }

    // Too long: cut the middle out and keep a short extension.
    let ext = base.rfind('.').map(|i| &base[i..]).filter(|e| e.len() <= 16).unwrap_or("");
    let mut end = MAX_STORED_NAME - ext.len();
    while !base.is_char_boundary(end) {
        end -= 1;
    }
    format!("{}{ext}", &base[..end])
}

/// An incoming file. It is written under a unique temporary name and only replaces
/// received_<name> on `commit`, so two senders of the same name never share a file and a
/// failed transfer leaves an earlier copy alone. Dropping it uncommitted deletes it.
pub struct PartFile {
    part: PathBuf,
    dest: PathBuf,
}

impl PartFile {
    pub fn new(out_dir: &Path, name: &str) -> PartFile {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let dest = output_path(out_dir, name);
        let mut part = dest.clone().into_os_string();
        part.push(format!(".{}.{}.part", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)));
        PartFile { part: PathBuf::from(part), dest }
    }

    /// Where to write and read while the transfer is running.
    pub fn path(&self) -> &Path {
        &self.part
    }

    /// The final received_<name> path.
    pub fn dest(&self) -> &Path {
        &self.dest
    }

    /// Move the finished file to its final name.
    pub fn commit(self) -> io::Result<()> {
        fs::rename(&self.part, &self.dest)
    }
}

impl Drop for PartFile {
    fn drop(&mut self) {
        // After a successful commit there is nothing left under this name.
        let _ = fs::remove_file(&self.part);
    }
}

pub fn fill_buf(r: &mut impl Read, buf: &mut [u8]) -> io::Result<usize> {
    let mut filled = 0;

    while filled < buf.len() {
        match r.read(&mut buf[filled..]) {
            Ok(0) => break,
            Ok(n) => filled += n,
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(e),
        }
    }

    Ok(filled)
}

pub fn pause(d: Duration) {
    if d.is_zero() {
        return;
    }
    
    let deadline = Instant::now() + d;
    
    if d > Duration::from_micros(600) {
        thread::sleep(d - Duration::from_micros(400));
    }
    
    while Instant::now() < deadline {
        std::hint::spin_loop();
    }
}

pub fn is_timeout(e: &io::Error) -> bool {
    matches!(e.kind(), io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitize_blocks_traversal() {
        assert_eq!(sanitize_filename("../../etc/passwd"), "passwd");
        assert_eq!(sanitize_filename(".."), "unnamed");
    }

    #[test]
    fn long_names_are_shortened_and_keep_the_extension() {
        let name = sanitize_filename(&format!("{}.pdf", "é".repeat(200)));
        assert!(name.len() <= MAX_STORED_NAME && name.ends_with(".pdf"));
    }

    #[test]
    fn part_file_replaces_the_old_copy_only_on_commit() {
        let dir = std::env::temp_dir().join(format!("ft-part-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        fs::write(output_path(&dir, "f"), b"old").unwrap();

        let (a, b) = (PartFile::new(&dir, "f"), PartFile::new(&dir, "f"));
        assert_ne!(a.path(), b.path());
        fs::write(a.path(), b"half").unwrap();
        drop(a); // aborted
        assert_eq!(fs::read(output_path(&dir, "f")).unwrap(), b"old");
        fs::write(b.path(), b"new").unwrap();
        b.commit().unwrap();
        assert_eq!(fs::read(output_path(&dir, "f")).unwrap(), b"new");
        fs::remove_dir_all(&dir).unwrap();
    }
}
