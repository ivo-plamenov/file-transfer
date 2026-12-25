use std::io::{BufRead, BufReader, Write};
use std::net::TcpStream;

pub fn run_tcp_client() -> std::io::Result<()> {
    let mut stream = TcpStream::connect("127.0.0.1:5555")?;
    let mut reader = BufReader::new(stream.try_clone()?);

    println!("[tcp_client] connected to the tcp_server");

    for message in ["Hello!", "Echo 1", "Echo 2", "Echo 3", "Echo 4", "Goodbye!"] {
        println!("[tcp_client] sending message: {}", message);
        stream.write_all(format!("{message}\n").as_bytes())?;
        let mut reply = String::new();
        reader.read_line(&mut reply)?;

        println!("[tcp_client] received message: {}", reply.trim_end());
    }

    Ok(())
}