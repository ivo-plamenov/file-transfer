use std::time::Duration;
use std::{env, process};

use file_transfer::cli::{parse_value, ServerArgs};

pub const USAGE: &str = "\
Usage: udp_server [OPTIONS]

Options:
  -p, --port <port>            port (default 5555)
  -a, --addr <address>         address to bind (default 0.0.0.0)
  -o, --out <dir>              output directory (default received)
      --rcvbuf <bytes>         request this SO_RCVBUF (default: system)
      --trace-order            log the arrival order of sequence numbers
      --session-timeout <sec>  drop a silent transfer (default 15)
  -h, --help";

pub struct Config {
    pub common: ServerArgs,
    pub rcvbuf: Option<usize>,
    pub trace_order: bool,
    pub idle: Duration,
}

fn parse(mut args: impl Iterator<Item = String>) -> Result<Config, String> {
    let mut cfg = Config {
        common: ServerArgs::default(),
        rcvbuf: None,
        trace_order: false,
        idle: Duration::from_secs(15),
    };
    while let Some(a) = args.next() {
        match a.as_str() {
            "-h" | "--help" => {
                println!("{USAGE}");
                process::exit(0);
            }
            "--rcvbuf" => cfg.rcvbuf = Some(parse_value(&mut args, &a)?),
            "--trace-order" => cfg.trace_order = true,
            "--session-timeout" => cfg.idle = Duration::from_secs(parse_value(&mut args, &a)?),
            _ => cfg.common.accept(&a, &mut args)?,
        }
    }
    Ok(cfg)
}

pub fn parse_args() -> Config {
    parse(env::args().skip(1)).unwrap_or_else(|e| {
        eprintln!("error: {e}\n\n{USAGE}");
        process::exit(2);
    })
}
