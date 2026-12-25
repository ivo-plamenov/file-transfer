mod tcp_server;
mod cli;

use std::thread;
use std::time::Duration;
use tcp_server::run_tcp_server;

fn main() -> std::io::Result<()> {
    // Use a background thread to start the tcp_server
    let server = thread::spawn(|| {
        if let Err(e) = run_tcp_server() {
            eprintln!("tcp_server error: {}", e);
        }
    });

    thread::sleep(Duration::from_secs(1));
    server.join().expect("Server thread panicked.");

    Ok(())
}