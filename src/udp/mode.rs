#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UdpMode {
    /// Go-Back-N with cumulative ACKs (window 1 = stop-and-wait).
    GoBackN,
    /// No ACKs. The receiver appends chunks in the order they arrive (deliberately naive).
    BlastAppend,
    /// No ACKs. The receiver writes chunk `seq` at offset (seq - 1) * chunk_size.
    BlastPlace,
}

impl UdpMode {
    pub fn to_u8(self) -> u8 {
        match self {
            UdpMode::GoBackN => 0,
            UdpMode::BlastAppend => 1,
            UdpMode::BlastPlace => 2,
        }
    }

    pub fn from_u8(v: u8) -> Option<UdpMode> {
        match v {
            0 => Some(UdpMode::GoBackN),
            1 => Some(UdpMode::BlastAppend),
            2 => Some(UdpMode::BlastPlace),
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            UdpMode::GoBackN => "gbn",
            UdpMode::BlastAppend => "blast-append",
            UdpMode::BlastPlace => "blast-place",
        }
    }

    pub fn parse(s: &str) -> Option<UdpMode> {
        match s.to_lowercase().as_str() {
            "gbn" => Some(UdpMode::GoBackN),
            "blast-append" => Some(UdpMode::BlastAppend),
            "blast-place" => Some(UdpMode::BlastPlace),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn udp_mode_round_trip() {
        for mode in [UdpMode::GoBackN, UdpMode::BlastAppend, UdpMode::BlastPlace] {
            assert_eq!(UdpMode::from_u8(mode.to_u8()), Some(mode));
            assert_eq!(UdpMode::parse(mode.name()), Some(mode));
        }
    }
}
