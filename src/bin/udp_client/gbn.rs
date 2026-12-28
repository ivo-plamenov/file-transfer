use std::net::UdpSocket;
use std::time::{Duration, Instant};
use std::collections::VecDeque;
use std::fs::File;
use std::io::{self};

use file_transfer::util::{fill_buf, pause, is_timeout};
use file_transfer::udp::packet::Packet;

use crate::stats::Stats;
use crate::impair::{send_data, Corruptor};

#[allow(clippy::too_many_arguments)]
pub fn send_gbn(
    sock: &UdpSocket,
    file: &mut File,
    file_id: u32,
    chunk: usize,
    window: u32,
    delay: Duration,
    timeout: Duration,
    max_retries: u32,
    corruptor: &mut Corruptor,
    stats: &mut Stats,
) -> io::Result<()> {
    let mut inflight: VecDeque<Vec<u8>> = VecDeque::new(); // encoded datagrams, oldest first
    let mut base: u32 = 1; // oldest unacknowledged sequence number
    let mut next_seq: u32 = 1; // next new sequence number to send
    let mut eof = false;
    let mut buf = vec![0u8; chunk];
    let mut ack_buf = [0u8; 2048];
    let mut timer = Instant::now();
    let mut retries: u32 = 0;

    loop {
        // 1. Fill the window with new chunks.
        while !eof && next_seq - base < window {
            let n = fill_buf(file, &mut buf)?;
            if n == 0 {
                eof = true;
                break;
            }
            let pkt = Packet::Data { file_id, seq: next_seq, payload: &buf[..n] }.encode();
            send_data(sock, &pkt, corruptor, stats)?;
            stats.packets_sent += 1;
            stats.data_packets += 1;
            stats.bytes += n as u64;
            if inflight.is_empty() {
                timer = Instant::now();
            }
            inflight.push_back(pkt);
            next_seq += 1;
            pause(delay);
        }

        if inflight.is_empty() {
            return Ok(());
        }

        // 2. Wait for an ACK, but no longer than the oldest chunk's timer allows.
        let remaining = (timer + timeout).saturating_duration_since(Instant::now());
        sock.set_read_timeout(Some(remaining.max(Duration::from_millis(1))))?;
        match sock.recv(&mut ack_buf) {
            Ok(n) => {
                if let Ok(Packet::Ack { file_id: f, seq }) = Packet::decode(&ack_buf[..n])
                    && f == file_id
                    && seq >= base
                    && seq < next_seq
                {
                    for _ in base..=seq {
                        inflight.pop_front();
                    }
                    base = seq + 1;
                    timer = Instant::now();
                    retries = 0;
                }
            }
            Err(e) if is_timeout(&e) => {}
            Err(e) => return Err(e),
        }

        // 3. Timer expired for the oldest chunk: go back and resend the whole window.
        if !inflight.is_empty() && timer.elapsed() >= timeout {
            retries += 1;
            if retries > max_retries {
                return Err(io::Error::new(
                    io::ErrorKind::TimedOut,
                    format!(
                        "no progress on chunk {base} after {max_retries} retransmission rounds: peer unreachable"
                    ),
                ));
            }
            for pkt in &inflight {
                send_data(sock, pkt, corruptor, stats)?;
                stats.packets_sent += 1;
                stats.data_packets += 1;
                stats.retransmissions += 1;
                pause(delay);
            }
            timer = Instant::now();
        }
    }
}
