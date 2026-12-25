mod tcp_client;

use std::thread;
use tcp_client::run_tcp_client;

fn main() -> std::io::Result<()> {
    let client = thread::spawn(|| {
        if let Err(e) = run_tcp_client() {
            eprintln!("client error: {}", e);
        }
    });

    client.join().expect("client thread panicked.");

    Ok(())
}