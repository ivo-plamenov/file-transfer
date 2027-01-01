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
    Refused = 6,
}

impl Tag {
    fn from_u8(v: u8) -> Option<Tag> {
        match v {
            1 => Some(Tag::Start),
            2 => Some(Tag::Data),
            3 => Some(Tag::End),
            4 => Some(Tag::Ack),
            5 => Some(Tag::Report),
            6 => Some(Tag::Refused),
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
    Refused { file_id: u32, reason: String },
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
            Packet::Refused { file_id, reason } => {
                w.u8(Tag::Refused as u8).u32(*file_id).bytes(reason.as_bytes());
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
            Tag::Refused => Some(Packet::Refused {
                file_id,
                reason: String::from_utf8_lossy(r.rest()).into_owned(),
            }),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hashing::FileHashes;

    fn hex(v: &[u8]) -> String {
        v.iter().map(|b| format!("{b:02x}")).collect()
    }

    #[test]
    fn wire_format_is_unchanged() {
        let report = Report {
            ok: true, unique: 10, duplicates: 2, out_of_order: 3,
            max_distance: 4, corrupt: 1, bytes: 12_345, rcvbuf: 212_992,
            hashes: FileHashes { sha256: [1u8; DIGEST_LEN], md5: [2u8; 16], sha1: [3u8; 20] },
        };
        let cases: Vec<(Packet, &str)> = vec![
            (Packet::Ack { file_id: 1, seq: 2 }, "040000000100000002688b0d3e"),
            (Packet::Data { file_id: 7, seq: 3, payload: b"hello" }, "02000000070000000368656c6c6fa4af8526"),
            (
                Packet::Start { file_id: 5, size: 1000, chunk_size: 256, mode: UdpMode::BlastPlace, name: "x.bin".into() },
                "010000000500000000000003e800000100020005782e62696e689f1d57",
            ),
            (
                Packet::End { file_id: 1, total_chunks: 9, hash: [7u8; DIGEST_LEN] },
                "0300000001000000090707070707070707070707070707070707070707070707070707070707070707edf1405b",
            ),
            (
                Packet::Report { file_id: 9, report },
                "0500000009010000000a00000002000000030000000400000001000000000000303900034000010101010101010101010101010101010101010101010101010101010101010102020202020202020202020202020202030303030303030303030303030303030303030382d3a7fa",
            ),
        ];
        for (packet, expected) in cases {
            let bytes = packet.encode();
            assert_eq!(hex(&bytes), expected, "encoding changed for {packet:?}");
            assert!(Packet::decode(&bytes).is_ok(), "cannot decode {packet:?}");
        }
    }

    #[test]
    fn data_packet_round_trip() {
        let bytes = Packet::Data { file_id: 7, seq: 3, payload: b"hello" }.encode();
        assert_eq!(bytes.len(), DATA_OVERHEAD + 5);
        match Packet::decode(&bytes) {
            Ok(Packet::Data { file_id: 7, seq: 3, payload }) => assert_eq!(payload, b"hello"),
            other => panic!("unexpected: {other:?}"),
        }
    }

    #[test]
    fn start_packet_round_trip() {
        let bytes = Packet::Start {
            file_id: 5,
            size: 1000,
            chunk_size: 256,
            mode: UdpMode::BlastPlace,
            name: "x.bin".into(),
        }
            .encode();
        match Packet::decode(&bytes) {
            Ok(Packet::Start { file_id: 5, size: 1000, chunk_size: 256, mode, name }) => {
                assert_eq!(mode, UdpMode::BlastPlace);
                assert_eq!(name, "x.bin");
            }
            other => panic!("unexpected: {other:?}"),
        }
    }

    #[test]
    fn end_and_report_round_trip() {
        let digest = [7u8; DIGEST_LEN];
        let bytes = Packet::End { file_id: 1, total_chunks: 9, hash: digest }.encode();
        match Packet::decode(&bytes) {
            Ok(Packet::End { file_id: 1, total_chunks: 9, hash }) => assert_eq!(hash, digest),
            other => panic!("unexpected: {other:?}"),
        }

        let r = Report {
            ok: true, unique: 10, duplicates: 2, out_of_order: 3,
            max_distance: 4, corrupt: 1, bytes: 12_345, rcvbuf: 212_992,
            hashes: FileHashes { sha256: [1u8; DIGEST_LEN], md5: [2u8; 16], sha1: [3u8; 20] },
        };
        let bytes = Packet::Report { file_id: 9, report: r }.encode();
        match Packet::decode(&bytes) {
            Ok(Packet::Report { file_id: 9, report }) => assert_eq!(report, r),
            other => panic!("unexpected: {other:?}"),
        }
    }

    #[test]
    fn refused_round_trip() {
        let bytes = Packet::Refused { file_id: 3, reason: "disk full".into() }.encode();
        assert!(matches!(Packet::decode(&bytes),
            Ok(Packet::Refused { file_id: 3, reason }) if reason == "disk full"));
    }

    #[test]
    fn corrupted_datagram_is_detected() {
        let mut bytes = Packet::Data { file_id: 1, seq: 2, payload: b"payload" }.encode();
        bytes[10] ^= 0x01; // flip a single bit in the payload
        assert!(matches!(Packet::decode(&bytes), Err(DecodeError::BadChecksum)));
    }

    #[test]
    fn garbage_and_truncation_are_rejected() {
        assert!(Packet::decode(&[]).is_err());
        assert!(Packet::decode(&[99, 1, 2, 3, 4]).is_err());
        let bytes = Packet::Ack { file_id: 1, seq: 1 }.encode();
        assert!(Packet::decode(&bytes[..bytes.len() - 1]).is_err());
    }

    #[test]
    fn unknown_tag_is_rejected_even_with_a_valid_crc() {
        let mut w = Writer::with_capacity(8);
        w.u8(99).u32(1);
        assert_eq!(Packet::decode(&w.finish()).unwrap_err(), DecodeError::Malformed);
    }

    #[test]
    fn name_longer_than_the_datagram_is_rejected() {
        // Claims a 500-byte name but carries none.
        let mut w = Writer::with_capacity(32);
        w.u8(Tag::Start as u8).u32(1).u64(0).u32(1).u8(0).u16(500);
        assert_eq!(Packet::decode(&w.finish()).unwrap_err(), DecodeError::Malformed);
    }
}
