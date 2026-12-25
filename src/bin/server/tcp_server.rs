use std::io::{BufReader, BufRead, Write};
use std::net::{TcpListener, TcpStream};

use crate::cli::parse_args;

pub fn run_tcp_server() -> std::io::Result<()> {
    let cfg = parse_args();
    let bind = format!("{}:{}", cfg.host, cfg.port);

    let listener = TcpListener::bind(&bind)?;
    println!("listening on {}", &bind);

    for stream in listener.incoming() {
        match stream {
            Ok(stream) => {
                println!("[server] new client connection");
                handle_tcp_client(stream)?;
            }
            Err(e) => eprintln!("[server] error: {e}"),
        }
    }

    Ok(())
}

pub fn handle_tcp_client(mut stream: TcpStream) -> std::io::Result<()> {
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

        stream.write_all(line.as_bytes())?;
    }
}