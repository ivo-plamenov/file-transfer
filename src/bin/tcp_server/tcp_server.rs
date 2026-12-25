use std::io::{BufReader, BufRead, Write};
use std::net::{TcpListener, TcpStream};

use crate::cli::parse_args;

pub fn run_tcp_server() -> std::io::Result<()> {
    let cfg = parse_args();
    let bind = format!("{}:{}", cfg.common.host, cfg.common.port);

    let listener = TcpListener::bind(&bind)?;
    println!("listening on {}", &bind);

    for stream in listener.incoming() {
        match stream {
            Ok(stream) => {
                println!("[tcp_server] new tcp_client connection");
                handle_tcp_client(stream)?;
            }
            Err(e) => eprintln!("[tcp_server] error: {e}"),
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
            println!("[tcp_server] tcp_client disconnected");
            return Ok(());
        }

        let trimmed = line.trim_end();
        println!("[tcp_server][{}] received: {}", chrono::offset::Local::now(), trimmed);

        stream.write_all(line.as_bytes())?;
    }
}