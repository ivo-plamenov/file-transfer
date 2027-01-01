use std::fs::File;
use std::io::{self, Read, Write};
use std::net::TcpStream;
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use file_transfer::tcp::read_tcp_header;
use file_transfer::hashing::{comparison_lines, hash_file_all, FileHashes};
use file_transfer::util::{mb_per_sec, PartFile};

pub struct ActiveGuard;

static ACTIVE: AtomicUsize = AtomicUsize::new(0);

impl ActiveGuard {
    pub fn enter() -> (ActiveGuard, usize) {
        let now = ACTIVE.fetch_add(1, Ordering::SeqCst) + 1;
        (ActiveGuard, now)
    }
}

impl Drop for ActiveGuard {
    fn drop(&mut self) {
        ACTIVE.fetch_sub(1, Ordering::SeqCst);
    }
}

pub fn handle_tcp(mut stream: TcpStream, peer: &str, out_dir: &Path, buf_size: usize) -> io::Result<()> {
    // Protect against a client holding the thread.
    stream.set_read_timeout(Some(Duration::from_secs(30)))?;
    stream.set_write_timeout(Some(Duration::from_secs(30)))?;
    stream.set_nodelay(true)?; // two short reply lines: do not hold back the second one

    // 1. Header: name, size, expected SHA-256.
    let header = read_tcp_header(&mut stream)?;
    // Deleted automatically if anything below fails.
    let part = PartFile::new(out_dir, &header.name);
    let mut file = File::create(part.path())?;

    // 2. Body: loop until exactly header.size bytes have arrived.
    let start = Instant::now();
    let mut buf = vec![0u8; buf_size];
    let mut received: u64 = 0;

    while received < header.size {
        let want = (header.size - received).min(buf.len() as u64) as usize;
        let n = stream.read(&mut buf[..want])?;

        if n == 0 {
            return Err(io::Error::new(
                io::ErrorKind::UnexpectedEof,
                format!("client closed after {received} of {} bytes", header.size),
            ));
        }

        file.write_all(&buf[..n])?;
        received += n as u64;
    }

    let recv_secs = start.elapsed().as_secs_f64();
    drop(file); // close before re-reading it

    // Tell the client the data has arrived, so that hashing is not part of its send time.
    stream.write_all(format!("RECEIVED {received}\n").as_bytes())?;

    // 3. Verify the SHA 256
    let actual = hash_file_all(part.path(), buf_size)?;
    let ok = actual.sha256 == header.sha256;
    let path = part.dest().to_path_buf();
    part.commit()?;

    // 4. Send back the OK or MISMATCH verdict to the client
    let reply = format!("{} {received} {} {} {}\n",
        if ok { "OK" } else { "MISMATCH" },
        actual.sha256_hex(),
        actual.md5_hex(),
        actual.sha1_hex()
    );
    stream.write_all(reply.as_bytes())?;
    stream.flush()?;

    println!("[tcp] {peer} {} -> {}: received {received} bytes in {recv_secs:.3}s ({:.2} MB/s), sha256 {}",
        header.name,
        path.display(),
        mb_per_sec(received, recv_secs),
        if ok { "OK" } else { "MISMATCH" }
    );

    // Log the SHA-1/MD5
    let expected = FileHashes { sha256: header.sha256, ..actual };
    for line in comparison_lines(&expected, Some(&actual)).into_iter().take(1) {
        println!("[tcp]   {line}");
    }
    println!("[tcp]   received SHA-1 {}  MD5 {}", actual.sha1_hex(), actual.md5_hex());

    Ok(())
}
