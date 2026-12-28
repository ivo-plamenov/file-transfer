mod cli;
pub mod session;
pub mod receive;

use std::{fs, process};

use cli::parse_args;
use receive::run_udp;

fn main() {
    let cfg = parse_args();
    let bind = cfg.common.bind_address();

    fs::create_dir_all(&cfg.common.out).unwrap_or_else(|e| {
        eprintln!("[udp] cannot create {}: {e}", cfg.common.out.display());
        process::exit(1);
    });

    if let Err(e) = run_udp(&bind, &cfg.common.out, cfg.rcvbuf, cfg.trace_order, cfg.idle) {
        eprintln!("[udp] fatal: {e}");
        process::exit(1);
    }
}
