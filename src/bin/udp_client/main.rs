pub mod cli;
pub mod impair;
pub mod stats;
pub mod blast;
pub mod gbn;
pub mod output;
pub mod reliable;
pub mod send;

use std::process::ExitCode;

use file_transfer::results::{append_csv, print_hashes, print_original_digests};

use cli::{parse_args, USAGE};
use output::{csv_row, fmt_duration, log_transfer, print_stats};
use send::send_file;

fn main() -> ExitCode {
    let cfg = match parse_args() {
        Ok(c) => c,
        Err(e) => {
            eprintln!("error: {e}\n\n{USAGE}");
            return ExitCode::from(2);
        }
    };
    let common = &cfg.common;

    let chunks = cfg.sweep_chunks.clone().unwrap_or_else(|| vec![cfg.chunk]);
    let delays = cfg.sweep_delays.clone().unwrap_or_else(|| vec![cfg.delay]);

    println!(
        "sending {} file(s) to {} over udp, mode {}, window {}, chunk sizes {:?}, delays {:?}",
        common.files.len(),
        common.server,
        cfg.udp_mode.name(),
        cfg.window,
        chunks,
        delays.iter().map(|d| fmt_duration(*d)).collect::<Vec<_>>()
    );

    let mut results = Vec::new();
    let mut failures = 0;

    for path in &common.files {
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| path.display().to_string());
        for &chunk in &chunks {
            for &delay in &delays {
                for rep in 1..=common.repeat {
                    match send_file(&cfg, path, &name, chunk, delay) {
                        Ok(stats) => {
                            log_transfer(&stats);
                            print_hashes(&stats.original, stats.received.as_ref());
                            
                            if let Some(csv) = &common.csv
                                && let Err(e) = append_csv(csv, &common.label, rep, &csv_row(&stats))
                            {
                                eprintln!("cannot write {}: {e}", csv.display());
                            }
                            
                            if !stats.verified {
                                failures += 1;
                            }
                            results.push(stats);
                        }
                        Err(e) => {
                            eprintln!(
                                "{} (chunk {chunk}, delay {}, run {rep}/{}): failed: {e}",
                                path.display(),
                                fmt_duration(delay),
                                common.repeat
                            );
                            failures += 1;
                        }
                    }
                }
            }
        }
    }

    if !results.is_empty() {
        print_stats(&results);
        print_original_digests(results.iter().map(|s| (&s.original, s.file.as_str())));
    }

    if failures > 0 { ExitCode::FAILURE } else { ExitCode::SUCCESS }
}
