use std::io::{BufReader, BufRead, Write};
use std::net::{TcpListener, TcpStream};
use std::thread;
use std::time::Duration;

fn main() -> std::io::Result<()> {
    // Use a background thread to start the server
    let server = thread::spawn(|| {
        if let Err(e) = run_server() {
            eprintln!("server error: {}", e);
        }
    });

    thread::sleep(Duration::from_secs(1));
    server.join().expect("Server thread panicked.");

    Ok(())
}

fn run_server() -> std::io::Result<()> {
    let listener = TcpListener::bind("127.0.0.1:5555")?;
    println!("listening on 127.0.0.1:5555");

    for stream in listener.incoming() {
        match stream {
            Ok(stream) => {
                println!("[server] new client connection");
                handle_client(stream)?;
            }
            Err(e) => eprintln!("[server] error: {e}"),
        }
    }

    Ok(())
}

fn handle_client(mut stream: TcpStream) -> std::io::Result<()> {
    let mut reader = BufReader::new(stream.try_clone()?);

    loop {
        let mut line = String::new();
        let bytes = reader.read_line(&mut line)?;

        if bytes == 0 {
            println!("[server] client disconnected");
            return Ok(());
        }

        let trimmed = line.trim_end();
        println!("[server][{}] received: {}", chrono::offset::Local::now(), trimmed);

        stream.write_all(trimmed.as_bytes())?;
    }
}