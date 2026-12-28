mod cli;
mod receive;

use std::{fs, net::TcpListener, process, thread};

use cli::parse_args;
use receive::{handle_tcp, ActiveGuard};

fn main() {
    let cfg = parse_args();
    let bind = cfg.common.bind_address();

    fs::create_dir_all(&cfg.common.out).unwrap_or_else(|e| {
        eprintln!("[tcp] cannot create {}: {e}", cfg.common.out.display());
        process::exit(1);
    });

    let listener = TcpListener::bind(&bind).unwrap_or_else(|e| {
        eprintln!("cannot bind TCP {bind}: {e}");
        process::exit(1);
    });

    println!("listening on {bind} (TCP), saving to {}, buffer {} bytes", cfg.common.out.display(), cfg.buffer);

    for stream in listener.incoming() {
        match stream {
            Ok(stream) => {
                let out = cfg.common.out.clone();
                let buffer = cfg.buffer;

                thread::spawn(move || {
                    let peer = stream
                        .peer_addr()
                        .map(|a| a.to_string())
                        .unwrap_or_else(|_| "?".to_string());

                    let (_guard, active) = ActiveGuard::enter();
                    println!("[tcp] {peer} connected (active connections: {active})");

                    if let Err(e) = handle_tcp(stream, &peer, &out, buffer) {
                        eprintln!("[tcp] {peer}: error: {e}");
                    }
                });
            }
            Err(e) => eprintln!("[tcp] accept failed: {e}"),
        }
    }
}
