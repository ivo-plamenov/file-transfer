pub mod codec;
pub mod mode;
pub mod packet;
pub mod report;
pub mod socket;
pub mod tracker;

// ---- Sizes that make up the wire format. Named, so no bare 13, 20 or 1480 appears elsewhere.
pub const TAG_LEN: usize = 1;
pub const FILE_ID_LEN: usize = 4;
pub const SEQ_LEN: usize = 4;
pub const CRC_LEN: usize = 4;
/// Overhead of a Data datagram: tag + file id + sequence number + CRC (13 bytes).
pub const DATA_OVERHEAD: usize = TAG_LEN + FILE_ID_LEN + SEQ_LEN + CRC_LEN;

pub const IPV4_HEADER_LEN: usize = 20;
pub const UDP_HEADER_LEN: usize = 8;
pub const MAX_IP_PACKET: usize = 65_535;
pub const ETHERNET_MTU: usize = 1500;
/// Largest UDP payload: 65535 - 20 (IPv4 header) - 8 (UDP header) = 65507.
pub const MAX_UDP_DATAGRAM: usize = MAX_IP_PACKET - IPV4_HEADER_LEN - UDP_HEADER_LEN;
/// Largest chunk of file bytes that fits in one datagram.
pub const MAX_UDP_CHUNK: usize = MAX_UDP_DATAGRAM - DATA_OVERHEAD;

/// (Fits when chunk <= 1500 - 20 - 8 - 13 = 1459.)
pub fn exceeds_ethernet_mtu(chunk: usize) -> bool {
    IPV4_HEADER_LEN + UDP_HEADER_LEN + DATA_OVERHEAD + chunk > ETHERNET_MTU
}
