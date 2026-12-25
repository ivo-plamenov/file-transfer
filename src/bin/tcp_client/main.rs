mod tcp_client;

use std::thread;
use tcp_client::run_tcp_client;

fn main() -> std::io::Result<()> {
    let client = thread::spawn(|| {
        if let Err(e) = run_tcp_client() {
            eprintln!("tcp_client error: {}", e);
        }
    });

    client.join().expect("tcp_client thread panicked.");

    Ok(())
}