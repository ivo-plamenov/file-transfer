use std::process;
use std::time::Duration;

use file_transfer::cli::{next_value, parse_value, ClientArgs};
use file_transfer::udp::mode::UdpMode;
use file_transfer::udp::MAX_UDP_CHUNK;

pub const USAGE: &str = "\
Usage: udp_client [OPTIONS] <FILE>...

General:
  -s, --server <adress:port>
  -l, --list <listfile>
  -b, --buffer-size <bytes>
      --csv <FILE>
      --label <text>
  -n, --repeat <N>
  -h, --help

Transfer:
  -m, --udp-mode         gbn | blast-append | blast-placev(default gbn)
                                gbn: Go-Back-N, cumulative ACKs
                                blast-append: no ACKs, receiver appends chunks in arrival order
                                blast-place:  no ACKs, receiver writes chunk n at offset (n-1)*chunk
  -w, --window <N>              Go-Back-N window in chunks     (default 8; 1 = stop-and-wait)
  -d, --delay <DUR>             0, 10us, 100us, 1ms, 5ms ... (default 0)
  -t, --timeout-ms
  -r, --retries <N>
      --corrupt-pct <%>         flip one random bit in P % of the Data datagrams after the CRC was
                                computed (fault injection to exercise the receiver's CRC check)
      --sweep-chunks
      --sweep-delays";

pub struct Config {
    pub common: ClientArgs,
    pub chunk: usize,
    pub timeout: Duration,
    pub retries: u32,
    pub udp_mode: UdpMode,
    pub window: u32,
    pub delay: Duration,
    pub corrupt_pct: f64,
    pub sweep_chunks: Option<Vec<usize>>,
    pub sweep_delays: Option<Vec<Duration>>,
}

pub fn parse_duration(s: &str) -> Result<Duration, String> {
    let s = s.trim();

    if s == "0" {
        return Ok(Duration::ZERO);
    }

    let split = s
        .find(|c: char| !(c.is_ascii_digit() || c == '.'))
        .ok_or_else(|| format!("'{s}' needs a unit: ns, us, ms or s"))?;
    let (num, unit) = s.split_at(split);
    let v: f64 = num.parse().map_err(|_| format!("invalid duration '{s}'"))?;

    let secs = match unit {
        "ns" => v / 1e9,
        "us" | "µs" => v / 1e6,
        "ms" => v / 1e3,
        "s" => v,
        _ => return Err(format!("unknown duration unit '{unit}' in '{s}'")),
    };

    Ok(Duration::from_secs_f64(secs))
}

pub fn parse_list<T>(s: &str, f: impl Fn(&str) -> Result<T, String>) -> Result<Vec<T>, String> {
    s.split(',').map(|part| f(part.trim())).collect()
}

pub fn parse_args() -> Result<Config, String> {
    let mut args = std::env::args().skip(1);
    let mut cfg = Config {
        common: ClientArgs::default(),
        chunk: 0,
        timeout: Duration::from_millis(500),
        retries: 10,
        udp_mode: UdpMode::GoBackN,
        window: 8,
        delay: Duration::ZERO,
        corrupt_pct: 0.0,
        sweep_chunks: None,
        sweep_delays: None,
    };

    while let Some(arg) = args.next() {
        match arg.as_str() {
            "-h" | "--help" => {
                println!("{USAGE}");
                process::exit(0);
            }
            "-c" | "--chunk-size" => cfg.common.buffer = Some(parse_value(&mut args, &arg)?),
            "-m" | "--udp-mode" => {
                let v = next_value(&mut args, &arg)?;
                cfg.udp_mode = UdpMode::parse(&v)
                    .ok_or_else(|| format!("unknown UDP mode '{v}' (use gbn, blast-append or blast-place)"))?;
            }
            "-w" | "--window" => cfg.window = parse_value(&mut args, &arg)?,
            "-d" | "--delay" => cfg.delay = parse_duration(&next_value(&mut args, &arg)?)?,
            "-t" | "--timeout-ms" => cfg.timeout = Duration::from_millis(parse_value(&mut args, &arg)?),
            "-r" | "--retries" => cfg.retries = parse_value(&mut args, &arg)?,
            "--corrupt-pct" => {
                cfg.corrupt_pct = parse_value(&mut args, &arg)?;
                if !(0.0..=100.0).contains(&cfg.corrupt_pct) {
                    return Err("--corrupt-pct must be between 0 and 100".to_string());
                }
            }
            "--sweep-chunks" => {
                let v = next_value(&mut args, &arg)?;
                cfg.sweep_chunks = Some(parse_list(&v, |x| {
                    x.parse::<usize>().map_err(|e| format!("invalid chunk size '{x}': {e}"))
                })?);
            }
            "--sweep-delays" => {
                let v = next_value(&mut args, &arg)?;
                cfg.sweep_delays = Some(parse_list(&v, parse_duration)?);
            }
            _ => cfg.common.accept(&arg, &mut args)?,
        }
    }

    if cfg.common.files.is_empty() {
        return Err("no files given".to_string());
    }
    cfg.chunk = cfg.common.buffer.unwrap_or(1024);
    if cfg.window == 0 {
        return Err("window must be at least 1".to_string());
    }
    let sizes = cfg.sweep_chunks.clone().unwrap_or_else(|| vec![cfg.chunk]);
    for &c in &sizes {
        if c == 0 || c > MAX_UDP_CHUNK {
            return Err(format!("chunk size {c} invalid: must be 1..={MAX_UDP_CHUNK}"));
        }
    }
    
    Ok(cfg)
}
