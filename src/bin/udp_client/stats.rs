use std::time::Duration;

use file_transfer::hashing::FileHashes;
use file_transfer::udp::report::Report;
use file_transfer::util::mb_per_sec;

pub struct Stats {
    pub(crate) file: String,
    pub(crate) mode: String,
    pub(crate) chunk: usize,
    pub(crate) delay: Duration,
    pub(crate) window: u32,
    pub(crate) bytes: u64,
    pub(crate) data_packets: u64,
    pub(crate) packets_sent: u64,
    pub(crate) retransmissions: u64,
    pub(crate) injected_corrupt: u64,
    pub(crate) send_secs: f64,
    pub(crate) elapsed: Duration,
    pub(crate) verified: bool,
    pub(crate) original: FileHashes,
    pub(crate) received: Option<FileHashes>,
    pub(crate) report: Option<Report>,
}

impl Stats {
    pub fn new(file: &str, mode: String, chunk: usize, delay: Duration, window: u32) -> Stats {
        Stats {
            file: file.to_string(),
            mode,
            chunk,
            delay,
            window,
            bytes: 0,
            data_packets: 0,
            packets_sent: 0,
            retransmissions: 0,
            injected_corrupt: 0,
            send_secs: 0.0,
            elapsed: Duration::ZERO,
            verified: false,
            original: FileHashes::default(),
            received: None,
            report: None,
        }
    }

    pub fn loss_pct(&self) -> Option<f64> {
        let r = self.report?;
        if self.data_packets == 0 {
            return None;
        }
        let arrived = r.unique as u64 + r.duplicates as u64;
        let lost = self.data_packets.saturating_sub(arrived);
        Some(100.0 * lost as f64 / self.data_packets as f64)
    }

    pub fn send_rate(&self) -> f64 {
        mb_per_sec(self.bytes, self.send_secs)
    }

    pub fn throughput(&self) -> f64 {
        let delivered = self.report.as_ref().map_or(self.bytes, |r| r.bytes);
        mb_per_sec(delivered, self.send_secs)
    }
}