use std::io::{BufRead, BufReader, Write};
use std::net::TcpStream;
use std::thread;

fn main() -> std::io::Result<()> {
    let client = thread::spawn(|| {
        if let Err(e) = run_client() {
            eprintln!("client error: {}", e);
        }
    });

    client.join().expect("client thread panicked.");

    Ok(())
}

fn run_client() -> std::io::Result<()> {
    let mut stream = TcpStream::connect("127.0.0.1:5555")?;
    let mut reader = BufReader::new(stream.try_clone()?);

    println!("[client] connected to the server");

    for message in ["Hello!", "Echo 1", "Echo 2", "Echo 3", "Echo 4", "Goodbye!"] {
        println!("[client] sending message: {}", message);
        stream.write_all(format!("{message}\n").as_bytes())?;





        let mut reply = String::new();
        reader.read_line(&mut reply)?;

        println!("[client] received message: {}", reply.trim_end());
    }

    Ok(())
}