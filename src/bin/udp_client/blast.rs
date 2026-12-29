use std::fs::File;
use std::io::{self};
use std::net::UdpSocket;
use std::time::Duration;

use file_transfer::udp::packet::Packet;
use file_transfer::util::{fill_buf, pause};

use crate::stats::Stats;
use crate::impair::{send_data, Corruptor};

pub fn send_blast(
    sock: &UdpSocket,
    file: &mut File,
    file_id: u32,
    chunk: usize,
    delay: Duration,
    corruptor: &mut Corruptor,
    stats: &mut Stats,
) -> io::Result<()> {
    let mut buf = vec![0u8; chunk];
    let mut seq: u32 = 0;

    loop {
        let n = fill_buf(file, &mut buf)?;

        if n == 0 {
            return Ok(());
        }

        seq += 1;
        let pkt = Packet::Data { file_id, seq, payload: &buf[..n] }.encode();
        send_data(sock, &pkt, corruptor, stats)?;

        stats.packets_sent += 1;
        stats.data_packets += 1;
        stats.bytes += n as u64;

        pause(delay);
    }
}
