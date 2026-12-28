use std::fs::OpenOptions;
use std::io::{self, Write};
use std::path::Path;

use crate::hashing::{comparison_lines, FileHashes};

const CSV_HEADER: &str = "label,rep,file,protocol,mode,chunk,delay_us,window,file_bytes,data_datagrams,\
    retransmissions,loss_pct,send_mb_s,throughput_mb_s,out_of_order,max_distance,duplicates,corrupt,\
    injected_corrupt,rcvbuf,send_secs,total_secs,verified";

#[derive(Debug, Default)]
pub struct CsvRow<'a> {
    pub file: &'a str,
    pub protocol: &'a str,
    pub mode: &'a str,
    pub chunk: usize,
    pub delay_us: u128,
    pub window: u32,
    pub file_bytes: u64,
    pub data_datagrams: u64,
    pub retransmissions: u64,
    pub loss_pct: Option<f64>,
    pub send_mb_s: f64,
    pub throughput_mb_s: f64,
    pub out_of_order: u32,
    pub max_distance: u32,
    pub duplicates: u32,
    pub corrupt: u32,
    pub injected_corrupt: u64,
    pub rcvbuf: u32,
    pub send_secs: f64,
    pub total_secs: f64,
    pub verified: bool,
}

pub fn append_csv(path: &Path, label: &str, rep: u32, r: &CsvRow) -> io::Result<()> {
    let is_new = !path.exists();
    let mut f = OpenOptions::new().create(true).append(true).open(path)?;
    if is_new {
        writeln!(f, "{CSV_HEADER}")?;
    }
    writeln!(
        f,
        "{},{},{},{},{},{},{},{},{},{},{},{},{:.4},{:.4},{},{},{},{},{},{},{:.6},{:.6},{}",
        label.replace(',', ";"),
        rep,
        r.file,
        r.protocol,
        r.mode,
        r.chunk,
        r.delay_us,
        r.window,
        r.file_bytes,
        r.data_datagrams,
        r.retransmissions,
        r.loss_pct.map(|l| format!("{l:.4}")).unwrap_or_default(),
        r.send_mb_s,
        r.throughput_mb_s,
        r.out_of_order,
        r.max_distance,
        r.duplicates,
        r.corrupt,
        r.injected_corrupt,
        r.rcvbuf,
        r.send_secs,
        r.total_secs,
        r.verified
    )
}

pub fn print_hashes(original: &FileHashes, received: Option<&FileHashes>) {
    for line in comparison_lines(original, received) {
        println!("    {line}");
    }
}

pub fn print_original_digests<'a>(files: impl Iterator<Item = (&'a FileHashes, &'a str)>) {
    println!("\nSHA-256 of the original files (compare with `sha256sum`):");
    for (hashes, file) in files {
        println!("  {}  {file}", hashes.sha256_hex());
    }
}
