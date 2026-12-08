//! Art-Net's ArtDmx packet, the byte-only part (#1213): one UDP datagram in, the 15-bit universe and its channel
//! levels out. No socket, no adapter and no address grammar lives here (RULES A5, A14): the adapter and the one
//! address parser take this pure result when their units are built.
//!
//! ArtDmx carries zero-start-code DMX512 channel levels; channel 1 is the first byte of `data` (the start-code byte
//! itself is not in the packet). The length field is the number of channel bytes: an even count in `2..=512`.
//! Following Art-Net's forward-compatibility rule, extra bytes after those channels are ignored.

use std::fmt;

/// Every Art-Net packet starts with these eight bytes.
pub const ID: [u8; 8] = *b"Art-Net\0";
/// OpOutput / OpDmx, the only opcode this unit reads.
pub const OP_DMX: u16 = 0x5000;
/// Art-Net 4 is protocol version 14; later versions keep the same ArtDmx layout.
pub const MIN_PROTOCOL_VERSION: u16 = 14;
/// The fixed bytes before the channel data.
pub const HEADER_LEN: usize = 18;
/// ArtDmx lengths are even.
pub const MIN_CHANNELS: usize = 2;
/// One DMX universe has at most 512 channel levels.
pub const MAX_CHANNELS: usize = 512;
/// Net is seven bits and SubUni eight, so the port-address's highest value is 0x7fff.
pub const MAX_UNIVERSE: u16 = 0x7fff;

/// One valid ArtDmx datagram. `channels[0]` is channel 1 of `universe`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ArtDmx<'a> {
    pub universe: u16,
    pub channels: &'a [u8],
}

/// Why bytes are not an ArtDmx packet. Every variant is data, never a panic.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArtDmxError {
    /// Fewer than the fixed header's bytes arrived.
    ShortHeader { got: usize },
    /// The eight-byte Art-Net identifier did not match.
    BadId,
    /// A valid Art-Net packet, but not OpOutput / OpDmx.
    WrongOpcode { got: u16 },
    /// The packet predates Art-Net 4's protocol version.
    ProtocolVersion { got: u16 },
    /// ArtDmx's length must be even.
    OddLength { length: usize },
    /// ArtDmx carries 2 through 512 channel levels.
    LengthOutOfRange { length: usize },
    /// The datagram ended inside the channel data its length field promised.
    TruncatedData { length: usize, available: usize },
}

impl fmt::Display for ArtDmxError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ArtDmxError::ShortHeader { got } => {
                write!(f, "ArtDmx header needs {HEADER_LEN} bytes, got {got}")
            }
            ArtDmxError::BadId => write!(f, "not an Art-Net packet"),
            ArtDmxError::WrongOpcode { got } => write!(f, "not an ArtDmx opcode: 0x{got:04x}"),
            ArtDmxError::ProtocolVersion { got } => write!(
                f,
                "Art-Net protocol version {got} is below {MIN_PROTOCOL_VERSION}"
            ),
            ArtDmxError::OddLength { length } => write!(f, "ArtDmx length {length} is odd"),
            ArtDmxError::LengthOutOfRange { length } => write!(
                f,
                "ArtDmx length {length} is outside {MIN_CHANNELS}..={MAX_CHANNELS}"
            ),
            ArtDmxError::TruncatedData { length, available } => {
                write!(f, "ArtDmx length {length}, only {available} data bytes")
            }
        }
    }
}

impl std::error::Error for ArtDmxError {}

/// Read one ArtDmx datagram. The answer borrows `bytes`; malformed input is an error, never a panic.
pub fn parse_artdmx(bytes: &[u8]) -> Result<ArtDmx<'_>, ArtDmxError> {
    if bytes.len() < HEADER_LEN {
        return Err(ArtDmxError::ShortHeader { got: bytes.len() });
    }
    if !bytes.starts_with(&ID) {
        return Err(ArtDmxError::BadId);
    }
    let opcode = u16::from_le_bytes([bytes[8], bytes[9]]);
    if opcode != OP_DMX {
        return Err(ArtDmxError::WrongOpcode { got: opcode });
    }
    let version = u16::from_be_bytes([bytes[10], bytes[11]]);
    if version < MIN_PROTOCOL_VERSION {
        return Err(ArtDmxError::ProtocolVersion { got: version });
    }
    let sub_uni = bytes[14];
    let net = bytes[15] & 0x7f;
    let length = usize::from(u16::from_be_bytes([bytes[16], bytes[17]]));
    if length % 2 != 0 {
        return Err(ArtDmxError::OddLength { length });
    }
    if !(MIN_CHANNELS..=MAX_CHANNELS).contains(&length) {
        return Err(ArtDmxError::LengthOutOfRange { length });
    }
    let available = bytes.len() - HEADER_LEN;
    if available < length {
        return Err(ArtDmxError::TruncatedData { length, available });
    }
    let universe = (u16::from(net) << 8) | u16::from(sub_uni);
    Ok(ArtDmx {
        universe,
        channels: &bytes[HEADER_LEN..HEADER_LEN + length],
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn packet(universe: u16, channels: &[u8]) -> Vec<u8> {
        let mut out = Vec::with_capacity(HEADER_LEN + channels.len());
        out.extend_from_slice(&ID);
        out.extend_from_slice(&OP_DMX.to_le_bytes());
        out.extend_from_slice(&MIN_PROTOCOL_VERSION.to_be_bytes());
        out.extend_from_slice(&[0, 0]);
        out.push((universe & 0xff) as u8);
        out.push((universe >> 8) as u8);
        out.extend_from_slice(&(channels.len() as u16).to_be_bytes());
        out.extend_from_slice(channels);
        out
    }

    #[test]
    fn a_good_packet_gives_its_universe_and_channels() {
        let bytes = packet(0x0123, &[10, 20, 30, 40]);
        let got = parse_artdmx(&bytes).unwrap();
        assert_eq!(got.universe, 0x0123);
        assert_eq!(got.channels, &[10, 20, 30, 40]);
    }

    #[test]
    fn a_short_packet_or_short_data_is_refused() {
        assert_eq!(parse_artdmx(&[]), Err(ArtDmxError::ShortHeader { got: 0 }));
        assert_eq!(
            parse_artdmx(&[0u8; HEADER_LEN - 1]),
            Err(ArtDmxError::ShortHeader {
                got: HEADER_LEN - 1
            })
        );
        let mut bytes = packet(0, &[1, 2, 3, 4]);
        bytes.truncate(HEADER_LEN + 3);
        assert_eq!(
            parse_artdmx(&bytes),
            Err(ArtDmxError::TruncatedData {
                length: 4,
                available: 3
            })
        );
    }

    #[test]
    fn another_opcode_is_not_artdmx() {
        let mut bytes = packet(0, &[1, 2]);
        bytes[8..10].copy_from_slice(&0x2000u16.to_le_bytes());
        assert_eq!(
            parse_artdmx(&bytes),
            Err(ArtDmxError::WrongOpcode { got: 0x2000 })
        );
    }

    #[test]
    fn odd_and_over_long_data_are_refused() {
        let bytes = packet(0, &[1, 2, 3]);
        assert_eq!(
            parse_artdmx(&bytes),
            Err(ArtDmxError::OddLength { length: 3 })
        );

        let bytes = packet(0, &[0u8; MAX_CHANNELS + 2]);
        assert_eq!(
            parse_artdmx(&bytes),
            Err(ArtDmxError::LengthOutOfRange {
                length: MAX_CHANNELS + 2
            })
        );
    }

    #[test]
    fn the_highest_universe_reads() {
        let bytes = packet(MAX_UNIVERSE, &[255, 254]);
        let got = parse_artdmx(&bytes).unwrap();
        assert_eq!(got.universe, MAX_UNIVERSE);
        assert_eq!(got.channels, &[255, 254]);
    }

    #[test]
    fn trailing_bytes_are_ignored() {
        let mut bytes = packet(0, &[1, 2]);
        bytes.extend_from_slice(&[99, 98]);
        let got = parse_artdmx(&bytes).unwrap();
        assert_eq!(got.channels, &[1, 2]);
    }

    #[test]
    fn arbitrary_bytes_never_panic() {
        let mut state = 0x1234_5678u32;
        for len in 0..600usize {
            let mut bytes = vec![0u8; len];
            for byte in &mut bytes {
                state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                *byte = (state >> 24) as u8;
            }
            let _ = parse_artdmx(&bytes);
        }
    }
}
