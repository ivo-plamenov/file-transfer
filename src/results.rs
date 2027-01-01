use std::fs::OpenOptions;
use std::io::{self, Write};
use std::path::Path;

use crate::hashing::{comparison_lines, FileHashes};

const CSV_HEADER: &str = "label,rep,file,protocol,mode,chunk,delay_us,window,file_bytes,data_datagrams,\
    retransmissions,loss_pct,send_mb_s,goodput_mb_s,out_of_order,max_distance,duplicates,corrupt,\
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
    pub goodput_mb_s: f64,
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

/// Keep free text from adding columns or rows.
fn csv_field(text: &str) -> String {
    text.replace([',', '\n', '\r'], ";").replace('"', "'")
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
        csv_field(label),
        rep,
        csv_field(r.file),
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
        r.goodput_mb_s,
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn header_and_rows_have_the_same_number_of_columns() {
        let path = std::env::temp_dir().join(format!("nft-csv-{}.csv", std::process::id()));
        let _ = std::fs::remove_file(&path);
        append_csv(&path, "a,b", 1, &CsvRow::default()).unwrap();
        append_csv(&path, "x", 2, &CsvRow { file: "x,y.txt", ..CsvRow::default() }).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        std::fs::remove_file(&path).unwrap();
        let columns: Vec<usize> = text.lines().map(|l| l.split(',').count()).collect();
        assert_eq!(columns, [23, 23, 23]); // header once, then one line per run
    }
}
