use std::net::UdpSocket;
use std::thread;
use std::time::Duration;

fn main() -> std::io::Result<()> {
    let udp_client = thread::spawn(move || {
        if let Err(e) = run_udp_client() {
            eprintln!("tcp_client error: {}", e);
        }
    });

    thread::sleep(Duration::from_secs(1));
    udp_client.join().expect("Server thread panicked.");

    Ok(())
}

fn run_udp_client() -> std::io::Result<()> {
    let udp_socket = UdpSocket::bind("127.0.0.1:0")?;
    let server_address = "127.0.0.1:5556";
    println!("[udp tcp_client] sending datagrams to {server_address}");

    for datagram in ["ping", "one datagram", "one message", "done"] {
        udp_socket.send_to(datagram.as_bytes(), server_address)?;

        let mut buffer = [0u8; 1024];
        let (bytes, source) = udp_socket.recv_from(&mut buffer)?;

        // Dumb check of the received message
        if source.to_string() != server_address {
            eprintln!("[udp tcp_client] ignored packet from {source}");
            continue;
        }

        let message = String::from_utf8_lossy(&buffer[..bytes]);
        println!("[udp tcp_client] got back: {message}");
    }

    Ok(())
}