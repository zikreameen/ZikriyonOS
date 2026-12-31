//! ZDS wire-protocol v1 framing primitives.
//!
//! This module deliberately handles framing only. It does not authenticate peers,
//! allocate client slots, or dispatch requests. Those require the process/transport
//! prerequisites documented in docs/zds-ipc-contract.md.

pub const ZDS_PROTOCOL_MAGIC: [u8; 4] = *b"ZDS1";
pub const ZDS_PROTOCOL_VERSION: u16 = 1;
pub const ZDS_HEADER_LEN: usize = 20;
pub const ZDS_MAX_MESSAGE_LEN: usize = 256;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u16)]
pub enum ZdsOpcode {
    Hello = 1,
    SurfaceCreate = 2,
    SurfaceUpdate = 3,
    SurfaceDestroy = 4,
    FocusRequest = 5,
    EventRead = 6,
    Response = 0x8000,
}

impl ZdsOpcode {
    pub const fn from_raw(raw: u16) -> Option<Self> {
        match raw {
            1 => Some(Self::Hello),
            2 => Some(Self::SurfaceCreate),
            3 => Some(Self::SurfaceUpdate),
            4 => Some(Self::SurfaceDestroy),
            5 => Some(Self::FocusRequest),
            6 => Some(Self::EventRead),
            0x8000 => Some(Self::Response),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ZdsProtocolError {
    TruncatedHeader,
    BadMagic,
    UnsupportedVersion,
    UnknownOpcode,
    InvalidLength,
    ReservedFlags,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ZdsMessageHeader {
    pub opcode: ZdsOpcode,
    pub message_len: u32,
    pub request_id: u32,
}

fn read_u16(bytes: &[u8], offset: usize) -> u16 {
    u16::from_le_bytes([bytes[offset], bytes[offset + 1]])
}

fn read_u32(bytes: &[u8], offset: usize) -> u32 {
    u32::from_le_bytes([
        bytes[offset],
        bytes[offset + 1],
        bytes[offset + 2],
        bytes[offset + 3],
    ])
}

/// Decode a complete frame header. The input must contain exactly one complete
/// message, so trailing bytes cannot be accidentally interpreted as another frame.
pub fn decode_header(frame: &[u8]) -> Result<ZdsMessageHeader, ZdsProtocolError> {
    if frame.len() < ZDS_HEADER_LEN {
        return Err(ZdsProtocolError::TruncatedHeader);
    }
    if frame[0..4] != ZDS_PROTOCOL_MAGIC {
        return Err(ZdsProtocolError::BadMagic);
    }
    if read_u16(frame, 4) != ZDS_PROTOCOL_VERSION {
        return Err(ZdsProtocolError::UnsupportedVersion);
    }
    let opcode = ZdsOpcode::from_raw(read_u16(frame, 6))
        .ok_or(ZdsProtocolError::UnknownOpcode)?;
    let message_len = read_u32(frame, 8);
    if message_len < ZDS_HEADER_LEN as u32
        || message_len as usize > ZDS_MAX_MESSAGE_LEN
        || message_len as usize != frame.len()
    {
        return Err(ZdsProtocolError::InvalidLength);
    }
    if read_u32(frame, 16) != 0 {
        return Err(ZdsProtocolError::ReservedFlags);
    }
    Ok(ZdsMessageHeader {
        opcode,
        message_len,
        request_id: read_u32(frame, 12),
    })
}

/// Encode a header into caller-owned storage. Payload bytes are supplied by the
/// caller and are not copied or interpreted here.
pub fn encode_header(
    out: &mut [u8],
    opcode: ZdsOpcode,
    message_len: usize,
    request_id: u32,
) -> Result<(), ZdsProtocolError> {
    if out.len() < ZDS_HEADER_LEN {
        return Err(ZdsProtocolError::TruncatedHeader);
    }
    if !(ZDS_HEADER_LEN..=ZDS_MAX_MESSAGE_LEN).contains(&message_len) {
        return Err(ZdsProtocolError::InvalidLength);
    }
    out[0..4].copy_from_slice(&ZDS_PROTOCOL_MAGIC);
    out[4..6].copy_from_slice(&ZDS_PROTOCOL_VERSION.to_le_bytes());
    out[6..8].copy_from_slice(&(opcode as u16).to_le_bytes());
    out[8..12].copy_from_slice(&(message_len as u32).to_le_bytes());
    out[12..16].copy_from_slice(&request_id.to_le_bytes());
    out[16..20].copy_from_slice(&0u32.to_le_bytes());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip_header_and_request_id() {
        let mut frame = [0u8; ZDS_HEADER_LEN + 4];
        let frame_len = frame.len();
        encode_header(&mut frame, ZdsOpcode::SurfaceCreate, frame_len, 0x1234).unwrap();
        let decoded = decode_header(&frame).unwrap();
        assert_eq!(decoded.opcode, ZdsOpcode::SurfaceCreate);
        assert_eq!(decoded.message_len as usize, frame.len());
        assert_eq!(decoded.request_id, 0x1234);
    }

    #[test]
    fn rejects_truncated_and_malformed_frames() {
        assert_eq!(decode_header(&[0u8; 8]), Err(ZdsProtocolError::TruncatedHeader));

        let mut frame = [0u8; ZDS_HEADER_LEN];
        encode_header(&mut frame, ZdsOpcode::Hello, ZDS_HEADER_LEN, 1).unwrap();
        frame[0] = b'X';
        assert_eq!(decode_header(&frame), Err(ZdsProtocolError::BadMagic));

        encode_header(&mut frame, ZdsOpcode::Hello, ZDS_HEADER_LEN, 1).unwrap();
        frame[16] = 1;
        assert_eq!(decode_header(&frame), Err(ZdsProtocolError::ReservedFlags));
    }

    #[test]
    fn rejects_unknown_opcode_and_inexact_length() {
        let mut frame = [0u8; ZDS_HEADER_LEN];
        encode_header(&mut frame, ZdsOpcode::Hello, ZDS_HEADER_LEN, 1).unwrap();
        frame[6..8].copy_from_slice(&99u16.to_le_bytes());
        assert_eq!(decode_header(&frame), Err(ZdsProtocolError::UnknownOpcode));

        encode_header(&mut frame, ZdsOpcode::Hello, ZDS_HEADER_LEN + 1, 1).unwrap();
        assert_eq!(decode_header(&frame), Err(ZdsProtocolError::InvalidLength));
    }

    #[test]
    fn rejects_oversized_encode() {
        let mut frame = [0u8; ZDS_HEADER_LEN];
        assert_eq!(
            encode_header(&mut frame, ZdsOpcode::Hello, ZDS_MAX_MESSAGE_LEN + 1, 1),
            Err(ZdsProtocolError::InvalidLength)
        );
    }
}
