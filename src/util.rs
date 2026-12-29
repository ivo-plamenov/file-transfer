use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use std::thread;
use std::io::{self, Read};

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

pub fn sanitize_filename(name: &str) -> String {
    Path::new(name)
        .file_name()
        .and_then(|n| n.to_str())
        .filter(|n| !n.is_empty())
        .unwrap_or("unnamed")
        .to_string()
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
}
