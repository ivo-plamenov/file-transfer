use std::{env, process};
use file_transfer::cli::{parse_value, ServerArgs};

pub const USAGE: &str = "\
Usage: tcp_sever [OPTIONS]

options:
    -a, --addr <address>
    -p, --port <port>
    -o, --out <dir>
    -b, --buffer-size <bytes>
    -h, --help
";

pub struct Config {
    pub common: ServerArgs,
    pub buffer: usize,
}

pub fn usage_exit() -> ! {
    eprintln!("{USAGE}");
    std::process::exit(2);
}

fn parse(mut args: impl Iterator<Item = String>) -> Result<Config, String> {
    let mut cfg = Config {
        common: ServerArgs::default(),
        buffer: 65_536,
    };

    while let Some(argument) = args.next() {
        match argument.as_str() {
            "-h" | "--help" => {
                println!("{USAGE}");
                process::exit(0);
            }
            "-b" | "--buffer-size" => {
                cfg.buffer = parse_value(&mut args, &argument)?;
                if cfg.buffer == 0 {
                    return Err("buffer size must be at least 1".to_string());
                }
            }
            _ => cfg.common.accept(&argument, &mut args)?,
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
