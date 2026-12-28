use std::net::UdpSocket;
use std::io::{self};
use std::time::Duration;

use file_transfer::util::is_timeout;
use file_transfer::udp::packet::Packet;

use crate::stats::Stats;

pub fn send_reliable<T>(
    sock: &UdpSocket,
    bytes: &[u8],
    timeout: Duration,
    max_retries: u32,
    stats: &mut Stats,
    accept: impl Fn(&Packet) -> Option<T>,
) -> io::Result<T> {
    sock.set_read_timeout(Some(timeout))?;
    let mut buf = [0u8; 2048];
    
    for _ in 0..=max_retries {
        sock.send(bytes)?;
        stats.packets_sent += 1;
        loop {
            match sock.recv(&mut buf) {
                Ok(n) => {
                    if let Ok(p) = Packet::decode(&buf[..n])
                        && let Some(v) = accept(&p)
                    {
                        return Ok(v);
                    }
                }
                Err(e) if is_timeout(&e) => break,
                Err(e) => return Err(e),
            }
        }
    }
    Err(io::Error::new(
        io::ErrorKind::TimedOut,
        format!("no response from the server after {} attempts", max_retries + 1),
    ))
}