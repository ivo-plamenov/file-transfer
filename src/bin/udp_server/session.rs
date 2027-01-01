use std::fs::{self, File};
use std::io::{self, Seek, SeekFrom, Write};
use std::time::Instant;

use file_transfer::hashing::Sha256Digest;
use file_transfer::udp::mode::UdpMode;
use file_transfer::udp::tracker::{ArrivalTracker, Arrival};
use file_transfer::util::PartFile;

pub struct Session {
    pub(crate) file: File,
    pub(crate) part: PartFile, // deleted when the session is dropped before completion
    pub(crate) name: String,
    pub(crate) size: u64,
    pub(crate) chunk_size: u32,
    pub(crate) total_chunks: u32,
    pub(crate) mode: UdpMode,
    pub(crate) tracker: ArrivalTracker,
    pub(crate) expected: u32, // Go-Back-N: next in-order sequence number we want (starts at 1)
    pub(crate) bytes: u64,    // payload bytes written to the file
    pub(crate) started: Instant,
    pub(crate) last_data: Instant,
    pub(crate) last_seen: Instant,
    pub(crate) corrupt: u32, // damaged datagrams from this peer during the transfer
    pub(crate) rcvbuf_errors_at_start: Option<u64>,
    pub(crate) end: Option<(Sha256Digest, u32)>, // End packet received: (sha256, total chunks)
    pub(crate) order: Vec<u32>,                  // sequence numbers in arrival order (--trace-order)
}


/// Apply one valid Data datagram to its session's file, according to the mode.
pub fn store(s: &mut Session, seq: u32, payload: &[u8], arrival: Arrival) -> io::Result<()> {
    match s.mode {
        UdpMode::GoBackN => {
            // Only the next in-order chunk is accepted; anything else is discarded (answered with a repeat of the last cumulative ACK).
            if seq == s.expected {
                s.file.write_all(payload)?;
                s.bytes += payload.len() as u64;
                s.expected += 1;
            }
        }
        UdpMode::BlastAppend => {
            // Naive: the file is whatever order the network delivered the chunks in.
            if arrival == Arrival::New {
                s.file.write_all(payload)?;
                s.bytes += payload.len() as u64;
            }
        }
        UdpMode::BlastPlace => {
            // Robust to reordering: chunk `seq` always lands at offset (seq - 1) * chunk_size.
            if arrival == Arrival::New {
                let offset = (seq as u64 - 1) * s.chunk_size as u64;
                if offset + payload.len() as u64 <= s.size {
                    s.file.seek(SeekFrom::Start(offset))?;
                    s.file.write_all(payload)?;
                    s.bytes += payload.len() as u64;
                }
            }
        }
    }
    Ok(())
}

pub fn udp_rcvbuf_errors() -> Option<u64> {
    let text = fs::read_to_string("/proc/net/snmp").ok()?;  // Linux-only (dumb hard-coding)
    let mut lines = text.lines().filter(|l| l.starts_with("Udp:"));
    let header = lines.next()?;
    let values = lines.next()?;
    let idx = header.split_whitespace().position(|c| c == "RcvbufErrors")?;

    values.split_whitespace().nth(idx)?.parse().ok()
}
