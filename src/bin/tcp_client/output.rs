use file_transfer::results::CsvRow;
use file_transfer::util::mb_per_sec;

use crate::send::Stats;

fn human_bytes(b: u64) -> String {
    const UNITS: [&str; 4] = ["B", "KiB", "MiB", "GiB"];
    let mut v = b as f64;
    let mut i = 0;

    while v >= 1024.0 && i < UNITS.len() - 1 {
        v /= 1024.0;
        i += 1;
    }
    if i == 0 {
        format!("{b} B")
    } else {
        format!("{v:.2} {}", UNITS[i])
    }
}

fn verdict(ok: bool) -> &'static str {
    if ok { "OK" } else { "MISMATCH" }
}

/// One log line per finished transfer.
pub fn log_transfer(s: &Stats) {
    let secs = s.elapsed.as_secs_f64();
    let server = match s.server_bytes {
        Some(b) => format!(", server received {b} bytes"),
        None => String::new(),
    };
    println!(
        "[tcp] {}: sent {} bytes in {secs:.3}s ({:.2} MB/s){server}, verdict {}",
        s.file,
        s.bytes,
        mb_per_sec(s.bytes, secs),
        verdict(s.verified),
    );
}

pub fn print_stats(all: &[Stats]) {
    println!(
        "\n{:<24} {:<5} {:>10} {:>9} {:>12}  STATUS",
        "FILE", "PROTO", "SIZE", "TIME", "THROUGHPUT"
    );
    for s in all {
        let secs = s.elapsed.as_secs_f64();
        println!(
            "{:<24} {:<5} {:>10} {:>8.3}s {:>7.2} MB/s  {}",
            s.file.chars().take(24).collect::<String>(),
            "tcp",
            human_bytes(s.bytes),
            secs,
            mb_per_sec(s.bytes, secs),
            verdict(s.verified)
        );
    }
}

/// The UDP-only columns stay 0. TCP has no separate data phase: both times are the whole
/// transfer, connect to verdict.
pub fn csv_row(s: &Stats) -> CsvRow<'_> {
    let secs = s.elapsed.as_secs_f64();
    CsvRow {
        file: &s.file,
        protocol: "tcp",
        mode: "tcp",
        chunk: s.buffer,
        file_bytes: s.bytes,
        send_mb_s: mb_per_sec(s.bytes, secs),
        goodput_mb_s: mb_per_sec(s.server_bytes.unwrap_or(s.bytes), secs),
        send_secs: secs,
        total_secs: secs,
        verified: s.verified,
        ..CsvRow::default()
    }
}
