use std::fs::{self, File};
use std::path::Path;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use std::io::{self};
use std::net::{ToSocketAddrs, UdpSocket};
use std::process;

use file_transfer::hashing::hash_file_all;
use file_transfer::udp::packet::Packet;
use file_transfer::udp::mode::UdpMode;

use crate::cli::Config;
use crate::stats::Stats;
use crate::gbn::send_gbn;
use crate::reliable::send_reliable;
use crate::blast::send_blast;
use crate::impair::Corruptor;

const MAX_NAME_LEN: usize = 1000;
const END_BASE_WAIT: Duration = Duration::from_secs(2);
const END_HASH_RATE: f64 = 50e6;

pub fn end_wait(timeout: Duration, size: u64) -> Duration {
    timeout.max(END_BASE_WAIT + Duration::from_secs_f64(size as f64 / END_HASH_RATE))
}

/// Read-buffer size for hashing the file before the transfer starts.
const HASH_BUF_LEN: usize = 65_536;

pub fn send_file(cfg: &Config, path: &Path, name: &str, chunk: usize, delay: Duration) -> io::Result<Stats> {
    if name.len() > MAX_NAME_LEN {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "file name too long"));
    }

    let size = fs::metadata(path)?.len();
    let total_chunks = u32::try_from(size.div_ceil(chunk as u64))
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "too many chunks: use a larger chunk size"))?;

    let hashes = hash_file_all(path, HASH_BUF_LEN)?;
    let mut file = File::open(path)?;

    // The local socket must be of the same address family as the server.
    let server = cfg
        .common
        .server
        .to_socket_addrs()?
        .next()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "no usable server address"))?;
    let sock = UdpSocket::bind(if server.is_ipv6() { "[::]:0" } else { "0.0.0.0:0" })?;
    sock.connect(server)?;

    let file_id = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.subsec_nanos())
        .unwrap_or(1)
        ^ process::id();

    let mut stats = Stats::new(name, cfg.udp_mode.name().to_string(), chunk, delay, cfg.window);
    stats.original = hashes;
    let start = Instant::now();

    // 1. Start: announce the file, chunk size and mode (control plane is always reliable).
    let start_pkt = Packet::Start {
        file_id,
        size,
        chunk_size: chunk as u32,
        mode: cfg.udp_mode,
        name: name.to_string(),
    }
        .encode();

    send_reliable(&sock, &start_pkt, cfg.timeout, cfg.retries, &mut stats, |p| match p {
        Packet::Ack { file_id: f, seq: 0 } if *f == file_id => Some(Ok(())),
        Packet::Refused { file_id: f, reason } if *f == file_id => Some(Err(reason.clone())),
        _ => None,
    })?
    .map_err(|reason| io::Error::other(format!("server refused the transfer: {reason}")))?;

    // 2. Data phase.
    let mut corruptor = Corruptor::new(cfg.corrupt_pct);
    let data_start = Instant::now();

    match cfg.udp_mode {
        UdpMode::GoBackN => send_gbn(
            &sock, &mut file, file_id, chunk, cfg.window, delay, cfg.timeout, cfg.retries, &mut corruptor, &mut stats,
        )?,
        UdpMode::BlastAppend | UdpMode::BlastPlace => {
            send_blast(&sock, &mut file, file_id, chunk, delay, &mut corruptor, &mut stats)?
        }
    }

    stats.send_secs = data_start.elapsed().as_secs_f64();

    // 3. End: total chunk count + SHA-256; the receiver answers with its Report.
    let end_pkt = Packet::End { file_id, total_chunks, hash: hashes.sha256 }.encode();
    let report = send_reliable(&sock, &end_pkt, end_wait(cfg.timeout, size), cfg.retries, &mut stats, |p| match p {
        Packet::Report { file_id: f, report } if *f == file_id => Some(*report),
        _ => None,
    })?;

    stats.elapsed = start.elapsed();
    stats.verified = report.ok;
    stats.received = Some(report.hashes);
    stats.report = Some(report);
    Ok(stats)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn end_wait_grows_with_file_size_and_never_shrinks_the_timeout() {
        let t = Duration::from_millis(20);
        assert_eq!(end_wait(t, 0), END_BASE_WAIT);
        assert_eq!(end_wait(t, 100_000_000), Duration::from_secs(4)); // 2 s + 100 MB / 50 MB/s
        assert_eq!(end_wait(Duration::from_secs(60), 0), Duration::from_secs(60));
    }
}
