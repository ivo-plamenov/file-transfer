use std::process;

use file_transfer::cli::ClientArgs;

pub const USAGE: &str = "\
Usage: tcp_client [OPTIONS] <FILE>...

Options:
  -s, --server <address:port>  (default 127.0.0.1:5555)
  -l, --list <file>            read more file paths, one per line
  -b, --buffer-size <bytes>    send buffer (default 65536)
      --csv <file>             append one row per transfer
      --label <text>           copied into the CSV row
  -n, --repeat <N>             runs per file (default 1)
  -h, --help";

pub struct Config {
    pub common: ClientArgs,
    pub buffer: usize,
}

pub fn parse_args() -> Result<Config, String> {
    let mut args = std::env::args().skip(1);
    let mut common = ClientArgs::default();

    while let Some(arg) = args.next() {
        match arg.as_str() {
            "-h" | "--help" => {
                println!("{USAGE}");
                process::exit(0);
            }
            _ => common.accept(&arg, &mut args)?,
        }
    }

    if common.files.is_empty() {
        return Err("no files given".to_string());
    }

    let buffer = common.buffer.unwrap_or(65_536);
    if buffer == 0 {
        return Err("buffer size must be at least 1".to_string());
    }

    Ok(Config { common, buffer })
}
