use std::fs::{self, File};
use std::io::{self, BufRead, BufReader, Read, Write};
use std::path::Path;
use std::time::{Duration, Instant};
use std::net::{TcpStream, ToSocketAddrs};

use file_transfer::tcp::{write_tcp_header, TcpHeader};
use file_transfer::hashing::{hash_file_all, FileHashes, DIGEST_LEN, MD5_LEN, SHA1_LEN};

pub struct Stats {
    pub file: String,
    pub buffer: usize,
    pub bytes: u64,
    pub server_bytes: Option<u64>,
    pub send_time: Duration, // until the server has all the bytes
    pub elapsed: Duration,   // connect until verdict, including the server's hashing
    pub verified: bool,
    pub original: FileHashes,
    pub received: Option<FileHashes>,
}

const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);

fn connect(server: &str) -> io::Result<TcpStream> {
    let mut last = io::Error::new(io::ErrorKind::InvalidInput, "no usable server address");
    for addr in server.to_socket_addrs()? {
        match TcpStream::connect_timeout(&addr, CONNECT_TIMEOUT) {
            Ok(stream) => return Ok(stream),
            Err(e) => last = e,
        }
    }
    Err(last)
}

pub fn send_file(server: &str, path: &Path, name: &str, buffer: usize) -> io::Result<Stats> {
    let size = fs::metadata(path)?.len();

    let hashes = hash_file_all(path, buffer)?;
    let mut file = File::open(path)?;

    let start = Instant::now();
    let mut stream = connect(server)?;
    stream.set_read_timeout(Some(Duration::from_secs(120)))?;
    stream.set_write_timeout(Some(Duration::from_secs(30)))?;
    stream.set_nodelay(true)?;

    // 1. header: name, size, sha256.
    let header = TcpHeader { name: name.to_string(), size, sha256: hashes.sha256 };
    write_tcp_header(&mut stream, &header)?;

    // 2. Stream the bytes
    let data_start = Instant::now();
    let mut buf = vec![0u8; buffer];
    let mut sent: u64 = 0;

    while sent < size {
        let want = (size - sent).min(buf.len() as u64) as usize;
        let n = file.read(&mut buf[..want])?;

        if n == 0 {
            return Err(io::Error::new(io::ErrorKind::UnexpectedEof, format!("file error while sending ({sent} of {size} bytes)"),
            ));
        }
        stream.write_all(&buf[..n])?;
        sent += n as u64;
    }
    stream.flush()?;

    // 3. "RECEIVED <n>" stops the send clock; the verdict follows once the server has hashed.
    let mut reader = BufReader::new((&stream).take(512));
    let mut line = String::new();
    reader.read_line(&mut line)?;
    let send_time = data_start.elapsed();
    if line.starts_with("RECEIVED ") {
        line.clear();
        reader.read_line(&mut line)?;
    }
    let elapsed = start.elapsed();

    let mut parts = line.split_whitespace();
    let verdict = parts.next().unwrap_or("");
    let server_bytes = parts.next().and_then(|s| s.parse::<u64>().ok());

    if verdict != "OK" && verdict != "MISMATCH" {
        return Err(io::Error::new(io::ErrorKind::InvalidData, format!("unexpected reply from server: {line:?}"), ));
    }

    let received = parts.next().zip(parts.next()).zip(parts.next()).and_then(|((a, b), c)| {
        Some(FileHashes {
            sha256: unhex::<DIGEST_LEN>(a)?,
            md5: unhex::<MD5_LEN>(b)?,
            sha1: unhex::<SHA1_LEN>(c)?,
        })
    });

    Ok(Stats {
        file: name.to_string(),
        buffer,
        bytes: sent,
        server_bytes,
        send_time,
        elapsed,
        verified: verdict == "OK",
        original: hashes,
        received,
    })
}

fn unhex<const N: usize>(text: &str) -> Option<[u8; N]> {
    if text.len() != 2 * N || !text.is_ascii() {
        return None;
    }

    let mut out = [0u8; N];
    for (i, byte) in out.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&text[2 * i..2 * i + 2], 16).ok()?;
    }

    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unhex_accepts_only_exact_hex() {
        assert_eq!(unhex::<2>("0aFf"), Some([0x0a, 0xff]));
        assert_eq!(unhex::<2>("0a"), None);
        assert_eq!(unhex::<2>("zzzz"), None);
    }
}
