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

#[cfg(test)]
mod tests {
    use super::*;
    use file_transfer::udp::packet::{DecodeError, Packet};

    #[test]
    fn zero_percent_never_corrupts_and_hundred_always_does() {
        let pkt = Packet::Data { file_id: 1, seq: 1, payload: b"hello world" }.encode();
        let mut never = Corruptor::new(0.0);
        let mut always = Corruptor::new(100.0);
        for _ in 0..1000 {
            assert!(never.maybe_corrupt(&pkt).is_none());
            let damaged = always.maybe_corrupt(&pkt).expect("100% must always corrupt");
            // exactly one bit differs, and the receiver's CRC check catches it
            let flipped: u32 = pkt.iter().zip(&damaged).map(|(a, b)| (a ^ b).count_ones()).sum();
            assert_eq!(flipped, 1);
            assert_eq!(Packet::decode(&damaged).unwrap_err(), DecodeError::BadChecksum);
        }
    }

    #[test]
    fn rate_is_roughly_the_requested_percentage() {
        let pkt = [0u8; 64];
        let mut c = Corruptor::new(10.0);
        let hits = (0..20_000).filter(|_| c.maybe_corrupt(&pkt).is_some()).count();
        assert!((1_600..=2_400).contains(&hits), "10% of 20000 should be near 2000, got {hits}");
    }
}
