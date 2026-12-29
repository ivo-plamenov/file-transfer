use std::io::{self, Read, Write};
use crate::hashing::{Sha256Digest, DIGEST_LEN};

pub const PACKET_MARKER: &[u8; 4] = b"FT01";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TcpHeader {
    pub name: String,
    pub size: u64,
    pub sha256: Sha256Digest,
}

pub fn write_tcp_header<W: Write>(writer: &mut W, header: &TcpHeader) -> io::Result<()> {
    let name_bytes = header.name.as_bytes();
    let len = u16::try_from(name_bytes.len())
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "File name too long"))?;

    let mut header_buffer = Vec::with_capacity(
        4 +
            2 +
            name_bytes.len() +
            8 +
            DIGEST_LEN);

    header_buffer.extend_from_slice(PACKET_MARKER);
    header_buffer.extend_from_slice(&len.to_be_bytes());
    header_buffer.extend_from_slice(name_bytes);
    header_buffer.extend_from_slice(&header.size.to_be_bytes());
    header_buffer.extend_from_slice(&header.sha256);

    writer.write_all(&header_buffer)
}

pub fn read_tcp_header<R: Read>(reader: &mut R) -> io::Result<TcpHeader> {
    let mut marker = [0u8; 4];
    reader.read_exact(&mut marker)?;

    if &marker != PACKET_MARKER {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "Invalid marker"));
    }

    let mut len = [0u8; 2];
    reader.read_exact(&mut len)?;

    let mut name = vec![0u8; u16::from_be_bytes(len) as usize];
    reader.read_exact(&mut name)?;

    let name = String::from_utf8(name)
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "File name is not valid UTF-8"))?;

    let mut size = [0u8; 8];
    reader.read_exact(&mut size)?;

    let mut sha256 = [0u8; DIGEST_LEN];
    reader.read_exact(&mut sha256)?;

    Ok(TcpHeader { name, size: u64::from_be_bytes(size), sha256 })
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Dribble<'a>(&'a [u8]);
    impl Read for Dribble<'_> {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            if self.0.is_empty() || buf.is_empty() {
                return Ok(0);
            }
            buf[0] = self.0[0];
            self.0 = &self.0[1..];
            Ok(1)
        }
    }

    #[test]
    fn tcp_header_survives_one_byte_reads() {
        let header = TcpHeader { name: "a.bin".into(), size: 42, sha256: [9u8; DIGEST_LEN] };
        let mut wire = Vec::new();

        write_tcp_header(&mut wire, &header).unwrap();

        let back = read_tcp_header(&mut Dribble(&wire)).unwrap();
        assert_eq!(back, header);
    }

    #[test]
    fn tcp_header_rejects_bad_magic_and_truncation() {
        let header = TcpHeader { name: "x".into(), size: 1, sha256: [0u8; DIGEST_LEN] };
        let mut wire = Vec::new();

        write_tcp_header(&mut wire, &header).unwrap();

        let mut bad = wire.clone();
        bad[0] = b'X';
        assert!(read_tcp_header(&mut bad.as_slice()).is_err());
        assert!(read_tcp_header(&mut &wire[..wire.len() - 1]).is_err());
    }
}
