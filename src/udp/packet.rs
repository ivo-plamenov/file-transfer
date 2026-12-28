use super::codec::{Reader, Writer};
use super::{CRC_LEN, DATA_OVERHEAD, TAG_LEN};
use crate::crc32::crc32;
use crate::hashing::{Sha256Digest, DIGEST_LEN};
use crate::udp::mode::UdpMode;
use crate::udp::report::Report;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
enum Tag {
    Start = 1,
    Data = 2,
    End = 3,
    Ack = 4,
    Report = 5,
}

impl Tag {
    fn from_u8(v: u8) -> Option<Tag> {
        match v {
            1 => Some(Tag::Start),
            2 => Some(Tag::Data),
            3 => Some(Tag::End),
            4 => Some(Tag::Ack),
            5 => Some(Tag::Report),
            _ => None,
        }
    }
}

#[derive(Debug)]
pub enum Packet<'a> {
    Start { file_id: u32, size: u64, chunk_size: u32, mode: UdpMode, name: String },
    Data { file_id: u32, seq: u32, payload: &'a [u8] },
    End { file_id: u32, total_chunks: u32, hash: Sha256Digest },
    Ack { file_id: u32, seq: u32 },
    Report { file_id: u32, report: Report },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DecodeError {
    /// Too short, unknown tag, or inconsistent lengths.
    Malformed,
    /// The CRC did not match: the datagram was damaged in transit.
    BadChecksum,
}

impl<'a> Packet<'a> {
    pub fn encode(&self) -> Vec<u8> {
        let capacity = match self {
            Packet::Data { payload, .. } => DATA_OVERHEAD + payload.len(), _ => 64,
        };
        let mut w = Writer::with_capacity(capacity);
        
        match self {
            Packet::Start { file_id, size, chunk_size, mode, name } => {
                w.u8(Tag::Start as u8)
                    .u32(*file_id)
                    .u64(*size)
                    .u32(*chunk_size)
                    .u8(mode.to_u8())
                    .u16(name.len() as u16)
                    .bytes(name.as_bytes());
            }
            Packet::Data { file_id, seq, payload } => {
                w.u8(Tag::Data as u8).u32(*file_id).u32(*seq).bytes(payload);
            }
            Packet::End { file_id, total_chunks, hash } => {
                w.u8(Tag::End as u8).u32(*file_id).u32(*total_chunks).bytes(hash);
            }
            Packet::Ack { file_id, seq } => {
                w.u8(Tag::Ack as u8).u32(*file_id).u32(*seq);
            }
            Packet::Report { file_id, report } => {
                w.u8(Tag::Report as u8).u32(*file_id);
                report.write(&mut w);
            }
        }

        w.finish()
    }
    
    pub fn decode(buf: &'a [u8]) -> Result<Packet<'a>, DecodeError> {
        if buf.len() < TAG_LEN + CRC_LEN {
            return Err(DecodeError::Malformed);
        }

        let (body, crc_bytes) = buf.split_at(buf.len() - CRC_LEN);
        let expected = Reader::new(crc_bytes).u32().ok_or(DecodeError::Malformed)?;

        if crc32(body) != expected {
            return Err(DecodeError::BadChecksum);
        }

        Self::parse(body).ok_or(DecodeError::Malformed)
    }

    fn parse(body: &'a [u8]) -> Option<Packet<'a>> {
        let mut r = Reader::new(body);
        let tag = Tag::from_u8(r.u8()?)?;
        let file_id = r.u32()?; // every packet type has the file id right after the tag

        match tag {
            Tag::Start => {
                let size = r.u64()?;
                let chunk_size = r.u32()?;
                let mode = UdpMode::from_u8(r.u8()?)?;
                let name_len = r.u16()? as usize;
                let name = std::str::from_utf8(r.bytes(name_len)?).ok()?.to_string();

                Some(Packet::Start { file_id, size, chunk_size, mode, name })
            }
            Tag::Data => Some(Packet::Data { file_id, seq: r.u32()?, payload: r.rest() }),
            Tag::End => Some(Packet::End {
                file_id,
                total_chunks: r.u32()?,
                hash: r.array::<DIGEST_LEN>()?,
            }),
            Tag::Ack => Some(Packet::Ack { file_id, seq: r.u32()? }),
            Tag::Report => Some(Packet::Report { file_id, report: Report::read(&mut r)? }),
        }
    }
}
