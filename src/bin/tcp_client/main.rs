mod cli;
mod output;
mod send;

use std::process::ExitCode;
use file_transfer::results::{append_csv, print_hashes, print_original_digests};
use cli::{parse_args, USAGE};
use output::{csv_row, log_transfer, print_stats};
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

    println!(
        "sending {} file(s) to {} over tcp (buffer {} bytes)",
        common.files.len(),
        common.server,
        cfg.buffer
    );

    let mut results = Vec::new();
    let mut failures = 0;

    for path in &common.files {
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| path.display().to_string());

        for rep in 1..=common.repeat {
            match send_file(&common.server, path, &name, cfg.buffer) {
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
                    eprintln!("{} (buffer {}, run {rep}/{}): failed: {e}", path.display(), cfg.buffer, common.repeat);
                    failures += 1;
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
