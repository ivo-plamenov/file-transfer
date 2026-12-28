use std::time::Duration;

use file_transfer::results::CsvRow;
use file_transfer::udp::exceeds_ethernet_mtu;
use crate::stats::Stats;

pub fn fmt_duration(d: Duration) -> String {
    let us = d.as_micros();

    if us == 0 {
        "0".to_string()
    } else if us < 1000 {
        format!("{us}us")
    } else if us.is_multiple_of(1000) {
        format!("{}ms", us / 1000)
    } else {
        format!("{:.1}ms", us as f64 / 1000.0)
    }
}

pub fn log_transfer(s: &Stats) {
    let verdict = if s.verified { "OK" } else { "MISMATCH" };
    let r = s.report.unwrap_or_default();
    let loss = s.loss_pct().map(|l| format!("{l:.2}%")).unwrap_or_else(|| "-".to_string());
    let frag = if exceeds_ethernet_mtu(s.chunk) {
        " [datagram exceeds a 1500-byte MTU: IP fragmentation on Ethernet]"
    } else {
        ""
    };
    
    println!(
        "[udp/{}] {}: chunk {} B, delay {}, {} data datagrams ({} retransmitted), loss {loss}, \
         send {:.2} MB/s, throughput {:.2} MB/s; receiver: dup {}, out-of-order {} (max distance {}), \
         corrupt {} (injected {}), SO_RCVBUF {}; verdict {verdict}{frag}",
        s.mode,
        s.file,
        s.chunk,
        fmt_duration(s.delay),
        s.data_packets,
        s.retransmissions,
        s.send_rate(),
        s.throughput(),
        r.duplicates,
        r.out_of_order,
        r.max_distance,
        r.corrupt,
        s.injected_corrupt,
        r.rcvbuf,
    );
}

pub fn print_stats(all: &[Stats]) {
    println!(
        "\n{:<16} {:<12} {:>6} {:>6} {:>9} {:>7} {:>7} {:>10} {:>12} {:>6} {:>7} {:>5} {:>7}  STATUS",
        "FILE", "MODE", "CHUNK", "DELAY", "DATAGRAMS", "LOSS%", "RETX", "SEND MB/s", "THROUGHPUT MB/s",
        "OOO", "MAXDIST", "DUP", "CORRUPT"
    );
    for s in all {
        let r = s.report.unwrap_or_default();
        println!(
            "{:<16} {:<12} {:>6} {:>6} {:>9} {:>7} {:>7} {:>10.2} {:>12.2} {:>6} {:>7} {:>5} {:>7}  {}",
            s.file.chars().take(16).collect::<String>(),
            s.mode,
            s.chunk,
            fmt_duration(s.delay),
            s.data_packets,
            s.loss_pct().map(|l| format!("{l:.2}")).unwrap_or_else(|| "-".to_string()),
            s.retransmissions,
            s.send_rate(),
            s.throughput(),
            r.out_of_order,
            r.max_distance,
            r.duplicates,
            r.corrupt,
            if s.verified { "OK" } else { "MISMATCH" }
        );
    }
    println!(
        "\nLOSS% = data datagrams sent that never arrived intact / data datagrams sent.\n\
         SEND = file bytes offered per second of the data phase; THROUGHPUT = bytes that reached \
         the receiver's file per second of the data phase (1 MB = 10^6 bytes)."
    );
}

pub fn csv_row(s: &Stats) -> CsvRow<'_> {
    let r = s.report.unwrap_or_default();
    CsvRow {
        file: &s.file,
        protocol: "udp",
        mode: &s.mode,
        chunk: s.chunk,
        delay_us: s.delay.as_micros(),
        window: s.window,
        file_bytes: s.bytes,
        data_datagrams: s.data_packets,
        retransmissions: s.retransmissions,
        loss_pct: s.loss_pct(),
        send_mb_s: s.send_rate(),
        throughput_mb_s: s.throughput(),
        out_of_order: r.out_of_order,
        max_distance: r.max_distance,
        duplicates: r.duplicates,
        corrupt: r.corrupt,
        injected_corrupt: s.injected_corrupt,
        rcvbuf: r.rcvbuf,
        send_secs: s.send_secs,
        total_secs: s.elapsed.as_secs_f64(),
        verified: s.verified,
    }
}
