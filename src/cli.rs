use std::path::PathBuf;

pub fn next_value(args: &mut impl Iterator<Item = String>, flag: &str) -> Result<String, String> {
    args.next().ok_or_else(|| format!("Missing argument: {}", flag))
}

pub fn parse_value<T>(args: &mut impl Iterator<Item = String>, flag: &str) -> Result<T, String>
where
    T: std::str::FromStr,
    T::Err: std::fmt::Display,
{
    next_value(args, flag)?.parse().map_err(|e| format!("invalid {flag}: {e}"))
}

pub struct ServerArgs {
    pub host: String,
    pub port: u16,
    pub out: PathBuf,
}

impl Default for ServerArgs {
    fn default() -> Self {
        ServerArgs {
            host: "0.0.0.0".to_string(),
            port: 5555,
            out: PathBuf::from("received"),
        }
    }
}

impl ServerArgs {
    pub fn accept(&mut self, arg: &str, args: &mut impl Iterator<Item = String>) -> Result<(), String> {
        match arg {
            "-a" | "--addr" => self.host = next_value(args, arg)?,
            "-p" | "--port" => self.port = parse_value(args, arg)?,
            "-o" | "--out" => self.out = PathBuf::from(next_value(args, arg)?),
            other => return Err(format!("Unknown argument: {}", other)),
        }
        Ok(())
    }

    pub fn bind_address(&self) -> String {
        format!("{}:{}", self.host, self.port)
    }
}