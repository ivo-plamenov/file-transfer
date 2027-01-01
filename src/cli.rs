use std::fs;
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
        // An IPv6 address needs brackets before a port can be appended.
        if self.host.contains(':') && !self.host.starts_with('[') {
            format!("[{}]:{}", self.host, self.port)
        } else {
            format!("{}:{}", self.host, self.port)
        }
    }
}

pub struct ClientArgs {
    pub server: String,
    pub files: Vec<PathBuf>,
    pub buffer: Option<usize>,
    pub csv: Option<PathBuf>,
    pub label: String,
    pub repeat: u32,
}

impl Default for ClientArgs {
    fn default() -> Self {
        ClientArgs {
            server: "127.0.0.1:5555".to_string(),
            files: Vec::new(),
            buffer: None,
            csv: None,
            label: String::new(),
            repeat: 1,
        }
    }
}

impl ClientArgs {
    pub fn accept(&mut self, arg: &str, args: &mut impl Iterator<Item = String>) -> Result<(), String> {
        match arg {
            "-s" | "--server" => self.server = next_value(args, arg)?,
            "-b" | "--buffer-size" => self.buffer = Some(parse_value(args, arg)?),
            "--csv" => self.csv = Some(PathBuf::from(next_value(args, arg)?)),
            "--label" => self.label = next_value(args, arg)?,
            "-n" | "--repeat" => {
                self.repeat = parse_value(args, arg)?;
                if self.repeat == 0 {
                    return Err("--repeat must be at least 1".to_string());
                }
            }
            "-l" | "--list" => {
                let list = next_value(args, arg)?;
                let text = fs::read_to_string(&list)
                    .map_err(|e| format!("cannot read list file {list}: {e}"))?;

                self.files.extend(
                    text.lines()
                        .map(str::trim)
                        // Allow commenting out the lines starting with #
                        .filter(|l| !l.is_empty() && !l.starts_with('#'))
                        .map(PathBuf::from),
                );
            }

            flag if flag.starts_with('-') => return Err(format!("unknown option {flag}")),
            path => self.files.push(PathBuf::from(path)),
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn client(words: &[&str]) -> Result<ClientArgs, String> {
        let mut args = words.iter().map(|w| w.to_string());
        let mut out = ClientArgs::default();
        while let Some(a) = args.next() {
            out.accept(&a, &mut args)?;
        }
        Ok(out)
    }

    #[test]
    fn bind_address_brackets_ipv6() {
        let with = |host: &str| ServerArgs { host: host.into(), ..ServerArgs::default() }.bind_address();
        assert_eq!(with("::1"), "[::1]:5555");
        assert_eq!(with("[::1]"), "[::1]:5555");
        assert_eq!(with("0.0.0.0"), "0.0.0.0:5555");
    }

    #[test]
    fn client_options_and_files() {
        let c = client(&["-s", "h:1", "a.txt", "-b", "512", "-n", "3", "b.pdf"]).unwrap();
        assert_eq!((c.server.as_str(), c.buffer, c.repeat), ("h:1", Some(512), 3));
        assert_eq!(c.files, [PathBuf::from("a.txt"), PathBuf::from("b.pdf")]);
        assert!(client(&["-n", "0"]).is_err());
        assert!(client(&["--nope"]).is_err());
        assert!(client(&["-b"]).is_err());
    }
}
