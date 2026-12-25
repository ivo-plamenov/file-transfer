use std::net::UdpSocket;
use std::thread;
use std::time::Duration;

fn main() -> std::io::Result<()> {
    let udp_server = thread::spawn(|| {
        if let Err(e) = run_udp_server() {
            eprintln!("tcp_server error: {}", e);
        }
    });
    
    thread::sleep(Duration::from_secs(1));
    udp_server.join().expect("Server thread panicked.");

    Ok(())
}

fn run_udp_server() -> std::io::Result<()> {
    let socket = UdpSocket::bind("127.0.0.1:5556")?;
    println!("[udp tcp_server] listening on 127.0.0.1:5556");

    loop {
        let mut buffer = [0u8; 1024];
        let (bytes, source) = socket.recv_from(&mut buffer)?;

        let message = String::from_utf8_lossy(&buffer[..bytes]);
        println!("[udp tcp_server] received {bytes} bytes from {source}: {message}");

        socket.send_to(&buffer[..bytes], source)?;
    }
}