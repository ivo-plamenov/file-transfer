use std::collections::HashMap;
use std::fs::{self, File};
use std::io;
use std::net::{SocketAddr, UdpSocket};
use std::path::{Path, PathBuf};

use std::time::{Duration, Instant};

use file_transfer::hashing::{comparison_lines, hash_file_all, FileHashes, Sha256Digest};
use file_transfer::util::{mb_per_sec, output_path};
use file_transfer::udp::packet::{Packet, DecodeError};
use file_transfer::udp::mode::UdpMode;
use file_transfer::udp::report::Report;
use file_transfer::udp::tracker::{ArrivalTracker, Arrival};
use file_transfer::udp::socket::bind_udp;

use crate::session::{Session, store, udp_rcvbuf_errors};

/// After the client's end packet, wait before declaring the missing chunks lost.
const SETTLE: Duration = Duration::from_millis(300);

/// Refuse transfers that would need more chunks than this. The arrival tracker keeps one
/// byte per chunk, so a forged Start packet could otherwise make us allocate gigabytes.
/// 2^26 chunks = at most 64 MiB of tracking state per transfer.
const MAX_CHUNKS_PER_TRANSFER: u64 = 1 << 26;

/// Read-buffer size used when re-reading a finished file to verify its SHA-256 (1 MiB).
const VERIFY_BUF_LEN: usize = 1 << 20;

struct UdpServer {
    sock: UdpSocket,
    out_dir: PathBuf,
    rcvbuf: usize,
    trace_order: bool,
    idle_timeout: Duration,
    sessions: HashMap<(SocketAddr, u32), Session>,
    finished: HashMap<(SocketAddr, u32), Report>,
    corrupt_total: u32,
}

impl UdpServer {
    fn on_datagram(&mut self, data: &[u8], peer: SocketAddr) -> io::Result<()> {
        let packet = match Packet::decode(data) {
            Ok(p) => p,
            Err(DecodeError::BadChecksum) => {
                self.corrupt_total += 1;
                return Ok(());
            }
            Err(DecodeError::Malformed) => return Ok(()),
        };

        match packet {
            Packet::Start { file_id, size, chunk_size, mode, name } => {
                self.on_start(peer, file_id, size, chunk_size, mode, name)?
            }
            Packet::Data { file_id, seq, payload } => self.on_data(peer, file_id, seq, payload)?,
            Packet::End { file_id, total_chunks, hash } => self.on_end(peer, file_id, total_chunks, hash)?,
            // Server never expects these from a client.
            Packet::Ack { .. } | Packet::Report { .. } => {}
        }

        Ok(())
    }

    fn on_start(
        &mut self,
        peer: SocketAddr,
        file_id: u32,
        size: u64,
        chunk_size: u32,
        mode: UdpMode,
        name: String,
    ) -> io::Result<()> {
        let key = (peer, file_id);
        if let Some(s) = self.sessions.get_mut(&key) {
            s.last_seen = Instant::now(); // duplicate Start: our Ack was lost, just re-Ack
        } else if !self.finished.contains_key(&key) {
            if chunk_size == 0 {
                return Ok(());
            }

            let total = size.div_ceil(chunk_size as u64);
            if total > MAX_CHUNKS_PER_TRANSFER {
                eprintln!("[udp] {peer}: refusing transfer of {total} chunks");
                return Ok(());
            }

            let path = output_path(&self.out_dir, &name);
            let file = match File::create(&path) {
                Ok(f) => f,
                Err(e) => {
                    eprintln!("[udp] cannot create {}: {e}", path.display());
                    return Ok(());
                }
            };

            if mode == UdpMode::BlastPlace
                && let Err(e) = file.set_len(size)
            {
                eprintln!("[udp] cannot size {}: {e}", path.display());
                return Ok(());
            }

            let now = Instant::now();
            self.sessions.insert(
                key,
                Session {
                    file,
                    path,
                    name,
                    size,
                    chunk_size,
                    total_chunks: total as u32,
                    mode,
                    tracker: ArrivalTracker::new(total as usize),
                    expected: 1,
                    bytes: 0,
                    started: now,
                    last_data: now,
                    last_seen: now,
                    corrupt_at_start: self.corrupt_total,
                    rcvbuf_errors_at_start: udp_rcvbuf_errors(),
                    end: None,
                    order: Vec::new(),
                },
            );
        }
        self.sock.send_to(&Packet::Ack { file_id, seq: 0 }.encode(), peer)?;

        Ok(())
    }

    fn on_data(&mut self, peer: SocketAddr, file_id: u32, seq: u32, payload: &[u8]) -> io::Result<()> {
        let key = (peer, file_id);
        let trace = self.trace_order;
        let Some(s) = self.sessions.get_mut(&key) else { return Ok(()) };

        let now = Instant::now();
        s.last_seen = now;
        s.last_data = now;

        if payload.len() > s.chunk_size as usize {
            return Ok(());
        }

        let arrival = s.tracker.record(seq);
        if arrival == Arrival::Invalid {
            return Ok(());
        }

        if trace {
            s.order.push(seq);
        }

        let reliable = s.mode == UdpMode::GoBackN;

        if let Err(e) = store(s, seq, payload, arrival) {
            eprintln!("[udp] {peer}: write failed: {e}; abandoning transfer");
            self.sessions.remove(&key);
            return Ok(());
        }

        if reliable {
            let ack = Packet::Ack { file_id, seq: s.expected - 1 }.encode();
            self.sock.send_to(&ack, peer)?;
        }

        Ok(())
    }

    fn on_end(&mut self, peer: SocketAddr, file_id: u32, total_chunks: u32, hash: Sha256Digest) -> io::Result<()> {
        let key = (peer, file_id);
        if let Some(report) = self.finished.get(&key) {
            // Our Report was lost: replay it.
            self.sock.send_to(&Packet::Report { file_id, report: *report }.encode(), peer)?;
            return Ok(());
        }

        if let Some(s) = self.sessions.get_mut(&key) {
            s.last_seen = Instant::now();
            if s.end.is_none() {
                s.end = Some((hash, total_chunks));
            }
        }

        self.try_finalize(key)
    }

    fn try_finalize(&mut self, key: (SocketAddr, u32)) -> io::Result<()> {
        let ready = match self.sessions.get(&key) {
            Some(s) if s.end.is_some() => {
                s.tracker.unique == s.total_chunks || s.last_data.elapsed() >= SETTLE
            }
            _ => false,
        };

        if ready {
            self.finalize(key)?;
        }

        Ok(())
    }

    fn finalize(&mut self, key: (SocketAddr, u32)) -> io::Result<()> {
        let Some(s) = self.sessions.remove(&key) else { return Ok(()) };
        let (peer, file_id) = key;
        let Some((expected_hash, _)) = s.end else { return Ok(()) };

        drop(s.file);

        let actual = hash_file_all(&s.path, VERIFY_BUF_LEN);
        let hash_ok = matches!(&actual, Ok(d) if d.sha256 == expected_hash);
        let ok = hash_ok && s.bytes == s.size;

        let report = Report {
            ok,
            unique: s.tracker.unique,
            duplicates: s.tracker.duplicates,
            out_of_order: s.tracker.out_of_order,
            max_distance: s.tracker.max_distance,
            corrupt: self.corrupt_total.saturating_sub(s.corrupt_at_start),
            bytes: s.bytes,
            rcvbuf: self.rcvbuf as u32,
            hashes: actual.as_ref().copied().unwrap_or_default(),
        };

        let secs = s.last_data.duration_since(s.started).as_secs_f64();
        let kernel = match (s.rcvbuf_errors_at_start, udp_rcvbuf_errors()) {
            (Some(a), Some(b)) => format!(", kernel RcvbufErrors +{}", b.saturating_sub(a)),
            _ => String::new(),
        };

        let verdict = match &actual {
            Ok(_) if ok => "OK".to_string(),
            Ok(_) => "MISMATCH".to_string(),
            Err(e) => format!("cannot hash file: {e}"),
        };

        println!(
            "[udp] {peer} {} -> {}: mode {}, chunk {} B, {}/{} chunks arrived, {} bytes written in {secs:.3}s ({:.2} MB/s), \
             dup {}, out-of-order {} (max distance {}), corrupt {}, SO_RCVBUF {}{kernel}, sha256 {verdict}",
            s.name,
            s.path.display(),
            s.mode.name(),
            s.chunk_size,
            s.tracker.unique,
            s.total_chunks,
            s.bytes,
            mb_per_sec(s.bytes, secs),
            report.duplicates,
            report.out_of_order,
            report.max_distance,
            report.corrupt,
            self.rcvbuf,
        );

        if let Ok(d) = &actual {
            let expected = FileHashes { sha256: expected_hash, ..*d };
            if let Some(line) = comparison_lines(&expected, Some(d)).into_iter().next() {
                println!("[udp]   {line}");
            }
        }

        if !s.order.is_empty() {
            let shown: Vec<String> = s.order.iter().take(60).map(|q| q.to_string()).collect();
            println!(
                "[udp] arrival order of sequence numbers (first {} of {}): {}",
                shown.len(),
                s.order.len(),
                shown.join(" ")
            );
            let trace_path = PathBuf::from(format!("{}.arrival.txt", s.path.display()));
            let text: Vec<String> = s.order.iter().map(|q| q.to_string()).collect();
            if let Err(e) = fs::write(&trace_path, text.join("\n")) {
                eprintln!("[udp] cannot write {}: {e}", trace_path.display());
            } else {
                println!("[udp] full arrival order written to {}", trace_path.display());
            }
        }

        self.finished.insert(key, report);
        self.sock.send_to(&Packet::Report { file_id, report }.encode(), peer)?;
        Ok(())
    }

    fn housekeeping(&mut self) -> io::Result<()> {
        let keys: Vec<(SocketAddr, u32)> = self.sessions.keys().copied().collect();

        for key in keys {
            self.try_finalize(key)?;
            if let Some(s) = self.sessions.get(&key)
                && s.last_seen.elapsed() > self.idle_timeout
            {
                let path = s.path.clone();
                eprintln!(
                    "[udp] {} {}: silent for {:?}, giving up and deleting partial file {}",
                    key.0,
                    s.name,
                    self.idle_timeout,
                    path.display()
                );
                self.sessions.remove(&key);
                let _ = fs::remove_file(&path);
            }
        }

        Ok(())
    }
}

pub fn run_udp(bind: &str, out_dir: &Path, rcvbuf: Option<usize>, trace_order: bool, idle: Duration, ) -> io::Result<()> {
    let (sock, actual) = bind_udp(bind, rcvbuf)?;
    sock.set_read_timeout(Some(Duration::from_millis(50)))?;

    match rcvbuf {
        Some(want) => println!("[udp] SO_RCVBUF requested {want} bytes, kernel granted {actual} bytes"),
        None => println!("[udp] SO_RCVBUF = {actual} bytes (system default)"),
    }

    let mut server = UdpServer {
        sock,
        out_dir: out_dir.to_path_buf(),
        rcvbuf: actual,
        trace_order,
        idle_timeout: idle,
        sessions: HashMap::new(),
        finished: HashMap::new(),
        corrupt_total: 0,
    };

    let mut buf = vec![0u8; 65_535];
    let mut last_tick = Instant::now();
    
    loop {
        match server.sock.recv_from(&mut buf) {
            Ok((n, peer)) => server.on_datagram(&buf[..n], peer)?,
            Err(e) if matches!(e.kind(), io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut) => {}
            Err(e) if e.kind() == io::ErrorKind::ConnectionReset => {}
            Err(e) => return Err(e),
        }
        if last_tick.elapsed() >= Duration::from_millis(50) {
            server.housekeeping()?;
            last_tick = Instant::now();
        }
    }
}
