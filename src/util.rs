use std::path::{Path, PathBuf};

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
