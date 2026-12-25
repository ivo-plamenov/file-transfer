use std::env;
use std::process;

pub const USAGE: &str = "\
Usage: tcp_sever [OPTIONS]

options:
    -a, --addr <address>
    -p, --port <port>
    -h, --help
";

pub struct Config {
    pub(crate) host: String,
    pub(crate) port: u16,
}

pub fn usage_exit() -> ! {
    eprintln!("{USAGE}");
    std::process::exit(2);
}

pub fn value(args: &mut impl Iterator<Item = String>) -> String {
    args.next().unwrap_or_else(|| usage_exit())
}

pub fn parse_args() -> Config {
    let mut cfg: Config = Config {
      host: "127.0.0.1".to_string(),
      port: 5555,
    };

    let mut args = env::args().skip(1);

    while let Some(argument) = args.next() {
        match argument.as_str() {
            "-a" | "--addr" => cfg.host = value(&mut args),
            "-p" | "--port" => cfg.port = value(&mut args).parse().unwrap_or_else(|_| usage_exit()),
            "-h" | "--help" => {
                println!("{}", USAGE);
                process::exit(0);
            }
            _ => usage_exit(),
        }
    }

    cfg
}