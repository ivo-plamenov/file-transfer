use std::io;
use std::net::UdpSocket;
use std::process;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::stats::Stats;

pub struct Corruptor {
    pct: f64,
    state: u64,
}

impl Corruptor {
    pub fn new(pct: f64) -> Corruptor {
        let nanos = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(1);
        Corruptor { pct, state: (nanos ^ (u64::from(process::id()) << 32)) | 1 }
    }

    fn next(&mut self) -> u64 {
        let mut x = self.state;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.state = x;
        x
    }

    pub fn maybe_corrupt(&mut self, datagram: &[u8]) -> Option<Vec<u8>> {
        if self.pct <= 0.0 || datagram.is_empty() {
            return None;
        }

        let roll = (self.next() >> 11) as f64 / (1u64 << 53) as f64;

        if roll * 100.0 >= self.pct {
            return None;
        }

        let bit = (self.next() % (datagram.len() as u64 * 8)) as usize;
        let mut damaged = datagram.to_vec();
        damaged[bit / 8] ^= 1 << (bit % 8);
        
        Some(damaged)
    }
}

pub fn send_data(sock: &UdpSocket, datagram: &[u8], corruptor: &mut Corruptor, stats: &mut Stats) -> io::Result<()> {
    match corruptor.maybe_corrupt(datagram) {
        Some(damaged) => {
            stats.injected_corrupt += 1;
            sock.send(&damaged)?;
        }
        None => {
            sock.send(datagram)?;
        }
    }

    Ok(())
}