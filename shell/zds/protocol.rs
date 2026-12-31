//! ZDS wire-protocol v1 framing and payload codecs.
//!
//! This module deliberately does not authenticate peers, allocate client slots,
//! or dispatch requests. Those require the process/transport prerequisites in
//! docs/zds-ipc-contract.md. Payloads are explicitly serialized; Rust struct
//! layouts are never sent over the wire.

pub const ZDS_PROTOCOL_MAGIC: [u8; 4] = *b"ZDS1";
pub const ZDS_PROTOCOL_VERSION: u16 = 1;
pub const ZDS_HEADER_LEN: usize = 20;
pub const ZDS_MAX_MESSAGE_LEN: usize = 256;
pub const ZDS_MAX_EVENT_BATCH: u16 = 32;
pub const ZDS_MAX_EVENT_RESPONSE_BATCH: usize = 8;
pub const ZDS_EVENT_WIRE_LEN: usize = 24;
pub const ZDS_MAX_PIXEL_WRITE_LEN: usize = ZDS_MAX_MESSAGE_LEN - ZDS_HEADER_LEN - 8;

const HELLO_PAYLOAD_LEN: usize = 0;
const SURFACE_CREATE_PAYLOAD_LEN: usize = 20;
const SURFACE_UPDATE_PAYLOAD_LEN: usize = 24;
const SURFACE_HANDLE_PAYLOAD_LEN: usize = 4;
const EVENT_READ_PAYLOAD_LEN: usize = 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u16)]
pub enum ZdsOpcode {
    Hello = 1,
    SurfaceCreate = 2,
    SurfaceUpdate = 3,
    SurfaceDestroy = 4,
    FocusRequest = 5,
    EventRead = 6,
    SurfacePixels = 7,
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
            7 => Some(Self::SurfacePixels),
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
    InvalidPayload,
    InvalidGeometry,
    InvalidSurfaceFormat,
    InvalidRequestFlags,
    ResponseIsNotRequest,
    NotResponse,
    InvalidResponsePayload,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ZdsResponseHeader {
    pub request_id: u32,
    pub status: u16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ZdsWireEvent {
    pub kind: u8,
    pub display_id: u8,
    pub code: u16,
    pub value: i32,
    pub x: i32,
    pub y: i32,
    pub sequence: u32,
    pub surface_id: u32,
}

impl ZdsWireEvent {
    pub const EMPTY: Self = Self {
        kind: 0,
        display_id: 0,
        code: 0,
        value: 0,
        x: 0,
        y: 0,
        sequence: 0,
        surface_id: 0,
    };
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ZdsMessageHeader {
    pub opcode: ZdsOpcode,
    pub message_len: u32,
    pub request_id: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ZdsSurfaceCreateRequest {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
    /// 0 = BGRA32, 1 = BGR24, 2 = RGB565.
    pub format: u8,
    pub visible: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ZdsSurfaceUpdateRequest {
    /// Server-issued, generation-tagged handle. Never a client-selected owner ID.
    pub handle: u32,
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
    pub visible: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ZdsSurfacePixelsRequest {
    pub handle: u32,
    pub offset: u32,
    pub data_len: u16,
    pub data: [u8; ZDS_MAX_PIXEL_WRITE_LEN],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ZdsRequest {
    Hello,
    SurfaceCreate(ZdsSurfaceCreateRequest),
    SurfaceUpdate(ZdsSurfaceUpdateRequest),
    SurfaceDestroy { handle: u32 },
    FocusRequest { handle: u32 },
    EventRead { max_events: u16 },
    SurfacePixels(ZdsSurfacePixelsRequest),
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

fn write_u16(bytes: &mut [u8], offset: usize, value: u16) {
    bytes[offset..offset + 2].copy_from_slice(&value.to_le_bytes());
}

fn write_u32(bytes: &mut [u8], offset: usize, value: u32) {
    bytes[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
}

fn validate_geometry(x: u32, y: u32, width: u32, height: u32) -> Result<(), ZdsProtocolError> {
    if width == 0 || height == 0 || x.checked_add(width).is_none() || y.checked_add(height).is_none() {
        return Err(ZdsProtocolError::InvalidGeometry);
    }
    Ok(())
}

/// Decode one complete frame header. The caller must pass exactly one frame.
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

/// Decode the common response header (status follows the 20-byte frame header).
pub fn decode_response_header(frame: &[u8]) -> Result<ZdsResponseHeader, ZdsProtocolError> {
    let header = decode_header(frame)?;
    if header.opcode != ZdsOpcode::Response {
        return Err(ZdsProtocolError::NotResponse);
    }
    if frame.len() < ZDS_HEADER_LEN + 2 {
        return Err(ZdsProtocolError::InvalidResponsePayload);
    }
    Ok(ZdsResponseHeader {
        request_id: header.request_id,
        status: read_u16(frame, ZDS_HEADER_LEN),
    })
}

/// A successful SURFACE_CREATE response carries one server-generated opaque handle.
pub fn decode_response_handle(frame: &[u8]) -> Result<(ZdsResponseHeader, u32), ZdsProtocolError> {
    let response = decode_response_header(frame)?;
    if frame.len() != ZDS_HEADER_LEN + 6 {
        return Err(ZdsProtocolError::InvalidResponsePayload);
    }
    let handle = read_u32(frame, ZDS_HEADER_LEN + 2);
    if handle == 0 {
        return Err(ZdsProtocolError::InvalidResponsePayload);
    }
    Ok((response, handle))
}

/// Decode the bounded event batch response into caller-owned storage.
pub fn decode_event_response(
    frame: &[u8],
    out: &mut [ZdsWireEvent],
) -> Result<(ZdsResponseHeader, usize), ZdsProtocolError> {
    let response = decode_response_header(frame)?;
    if frame.len() < ZDS_HEADER_LEN + 4 {
        return Err(ZdsProtocolError::InvalidResponsePayload);
    }
    let count = read_u16(frame, ZDS_HEADER_LEN + 2) as usize;
    if count > ZDS_MAX_EVENT_RESPONSE_BATCH || count > out.len()
        || frame.len() != ZDS_HEADER_LEN + 4 + count * ZDS_EVENT_WIRE_LEN
    {
        return Err(ZdsProtocolError::InvalidResponsePayload);
    }
    let mut index = 0usize;
    while index < count {
        let offset = ZDS_HEADER_LEN + 4 + index * ZDS_EVENT_WIRE_LEN;
        out[index] = ZdsWireEvent {
            kind: frame[offset],
            display_id: frame[offset + 1],
            code: read_u16(frame, offset + 2),
            value: i32::from_le_bytes([frame[offset + 4], frame[offset + 5], frame[offset + 6], frame[offset + 7]]),
            x: i32::from_le_bytes([frame[offset + 8], frame[offset + 9], frame[offset + 10], frame[offset + 11]]),
            y: i32::from_le_bytes([frame[offset + 12], frame[offset + 13], frame[offset + 14], frame[offset + 15]]),
            sequence: read_u32(frame, offset + 16),
            surface_id: read_u32(frame, offset + 20),
        };
        index += 1;
    }
    Ok((response, count))
}

/// Encode a header into caller-owned storage. Payload bytes are supplied separately.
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
    write_u16(out, 4, ZDS_PROTOCOL_VERSION);
    write_u16(out, 6, opcode as u16);
    write_u32(out, 8, message_len as u32);
    write_u32(out, 12, request_id);
    write_u32(out, 16, 0);
    Ok(())
}

/// Decode a request payload. The transport must supply authenticated peer identity
/// separately; no payload field is accepted as a client or process identity.
pub fn decode_request(
    opcode: ZdsOpcode,
    payload: &[u8],
) -> Result<ZdsRequest, ZdsProtocolError> {
    match opcode {
        ZdsOpcode::Hello => {
            if payload.len() != HELLO_PAYLOAD_LEN {
                return Err(ZdsProtocolError::InvalidPayload);
            }
            Ok(ZdsRequest::Hello)
        }
        ZdsOpcode::SurfaceCreate => {
            if payload.len() != SURFACE_CREATE_PAYLOAD_LEN {
                return Err(ZdsProtocolError::InvalidPayload);
            }
            let x = read_u32(payload, 0);
            let y = read_u32(payload, 4);
            let width = read_u32(payload, 8);
            let height = read_u32(payload, 12);
            validate_geometry(x, y, width, height)?;
            let format = payload[16];
            if format > 2 {
                return Err(ZdsProtocolError::InvalidSurfaceFormat);
            }
            let flags = payload[17];
            if flags & !1 != 0 || payload[18] != 0 || payload[19] != 0 {
                return Err(ZdsProtocolError::InvalidRequestFlags);
            }
            Ok(ZdsRequest::SurfaceCreate(ZdsSurfaceCreateRequest {
                x, y, width, height, format, visible: flags & 1 != 0,
            }))
        }
        ZdsOpcode::SurfaceUpdate => {
            if payload.len() != SURFACE_UPDATE_PAYLOAD_LEN {
                return Err(ZdsProtocolError::InvalidPayload);
            }
            let handle = read_u32(payload, 0);
            if handle == 0 {
                return Err(ZdsProtocolError::InvalidPayload);
            }
            let x = read_u32(payload, 4);
            let y = read_u32(payload, 8);
            let width = read_u32(payload, 12);
            let height = read_u32(payload, 16);
            validate_geometry(x, y, width, height)?;
            let flags = payload[20];
            if flags & !1 != 0 || payload[21] != 0 || payload[22] != 0 || payload[23] != 0 {
                return Err(ZdsProtocolError::InvalidRequestFlags);
            }
            Ok(ZdsRequest::SurfaceUpdate(ZdsSurfaceUpdateRequest {
                handle, x, y, width, height, visible: flags & 1 != 0,
            }))
        }
        ZdsOpcode::SurfaceDestroy | ZdsOpcode::FocusRequest => {
            if payload.len() != SURFACE_HANDLE_PAYLOAD_LEN {
                return Err(ZdsProtocolError::InvalidPayload);
            }
            let handle = read_u32(payload, 0);
            if handle == 0 {
                return Err(ZdsProtocolError::InvalidPayload);
            }
            if opcode == ZdsOpcode::SurfaceDestroy {
                Ok(ZdsRequest::SurfaceDestroy { handle })
            } else {
                Ok(ZdsRequest::FocusRequest { handle })
            }
        }
        ZdsOpcode::SurfacePixels => {
            if payload.len() < 9 || payload.len() > 8 + ZDS_MAX_PIXEL_WRITE_LEN {
                return Err(ZdsProtocolError::InvalidPayload);
            }
            let handle = read_u32(payload, 0);
            let offset = read_u32(payload, 4);
            let data_len = payload.len() - 8;
            if handle == 0 || offset.checked_add(data_len as u32).is_none() {
                return Err(ZdsProtocolError::InvalidPayload);
            }
            let mut data = [0u8; ZDS_MAX_PIXEL_WRITE_LEN];
            data[..data_len].copy_from_slice(&payload[8..]);
            Ok(ZdsRequest::SurfacePixels(ZdsSurfacePixelsRequest {
                handle, offset, data_len: data_len as u16, data,
            }))
        }
        ZdsOpcode::EventRead => {
            if payload.len() != EVENT_READ_PAYLOAD_LEN {
                return Err(ZdsProtocolError::InvalidPayload);
            }
            let max_events = read_u16(payload, 0);
            if max_events == 0 || max_events > ZDS_MAX_EVENT_BATCH {
                return Err(ZdsProtocolError::InvalidPayload);
            }
            Ok(ZdsRequest::EventRead { max_events })
        }
        ZdsOpcode::Response => Err(ZdsProtocolError::ResponseIsNotRequest),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ZdsDecodedRequest {
    pub header: ZdsMessageHeader,
    pub request: ZdsRequest,
}

impl ZdsRequest {
    pub const fn opcode(self) -> ZdsOpcode {
        match self {
            Self::Hello => ZdsOpcode::Hello,
            Self::SurfaceCreate(_) => ZdsOpcode::SurfaceCreate,
            Self::SurfaceUpdate(_) => ZdsOpcode::SurfaceUpdate,
            Self::SurfaceDestroy { .. } => ZdsOpcode::SurfaceDestroy,
            Self::FocusRequest { .. } => ZdsOpcode::FocusRequest,
            Self::EventRead { .. } => ZdsOpcode::EventRead,
            Self::SurfacePixels(_) => ZdsOpcode::SurfacePixels,
        }
    }
}

/// Validate a complete request frame, including its exact payload length.
pub fn decode_request_frame(frame: &[u8]) -> Result<ZdsDecodedRequest, ZdsProtocolError> {
    let header = decode_header(frame)?;
    let request = decode_request(header.opcode, &frame[ZDS_HEADER_LEN..])?;
    Ok(ZdsDecodedRequest { header, request })
}

/// Encode a complete request frame into caller-owned bounded storage.
pub fn encode_request_frame(
    out: &mut [u8],
    request: ZdsRequest,
    request_id: u32,
) -> Result<usize, ZdsProtocolError> {
    if out.len() < ZDS_HEADER_LEN {
        return Err(ZdsProtocolError::TruncatedHeader);
    }
    let payload_len = encode_request_payload(request, &mut out[ZDS_HEADER_LEN..])?;
    let frame_len = ZDS_HEADER_LEN + payload_len;
    if frame_len > ZDS_MAX_MESSAGE_LEN {
        return Err(ZdsProtocolError::InvalidLength);
    }
    encode_header(out, request.opcode(), frame_len, request_id)?;
    Ok(frame_len)
}

/// Encode a request payload into caller-owned storage and return the bytes written.
pub fn encode_request_payload(
    request: ZdsRequest,
    out: &mut [u8],
) -> Result<usize, ZdsProtocolError> {
    let needed = match request {
        ZdsRequest::Hello => HELLO_PAYLOAD_LEN,
        ZdsRequest::SurfaceCreate(_) => SURFACE_CREATE_PAYLOAD_LEN,
        ZdsRequest::SurfaceUpdate(_) => SURFACE_UPDATE_PAYLOAD_LEN,
        ZdsRequest::SurfaceDestroy { .. } | ZdsRequest::FocusRequest { .. } => SURFACE_HANDLE_PAYLOAD_LEN,
        ZdsRequest::EventRead { .. } => EVENT_READ_PAYLOAD_LEN,
        ZdsRequest::SurfacePixels(value) => 8 + value.data_len as usize,
    };
    if out.len() < needed {
        return Err(ZdsProtocolError::InvalidPayload);
    }

    match request {
        ZdsRequest::Hello => {}
        ZdsRequest::SurfaceCreate(value) => {
            validate_geometry(value.x, value.y, value.width, value.height)?;
            if value.format > 2 { return Err(ZdsProtocolError::InvalidSurfaceFormat); }
            write_u32(out, 0, value.x);
            write_u32(out, 4, value.y);
            write_u32(out, 8, value.width);
            write_u32(out, 12, value.height);
            out[16] = value.format;
            out[17] = value.visible as u8;
            out[18] = 0;
            out[19] = 0;
        }
        ZdsRequest::SurfaceUpdate(value) => {
            if value.handle == 0 { return Err(ZdsProtocolError::InvalidPayload); }
            validate_geometry(value.x, value.y, value.width, value.height)?;
            write_u32(out, 0, value.handle);
            write_u32(out, 4, value.x);
            write_u32(out, 8, value.y);
            write_u32(out, 12, value.width);
            write_u32(out, 16, value.height);
            out[20] = value.visible as u8;
            out[21] = 0;
            out[22] = 0;
            out[23] = 0;
        }
        ZdsRequest::SurfaceDestroy { handle } | ZdsRequest::FocusRequest { handle } => {
            if handle == 0 { return Err(ZdsProtocolError::InvalidPayload); }
            write_u32(out, 0, handle);
        }
        ZdsRequest::SurfacePixels(value) => {
            let data_len = value.data_len as usize;
            if value.handle == 0 || data_len == 0 || data_len > ZDS_MAX_PIXEL_WRITE_LEN
                || value.offset.checked_add(data_len as u32).is_none()
            {
                return Err(ZdsProtocolError::InvalidPayload);
            }
            write_u32(out, 0, value.handle);
            write_u32(out, 4, value.offset);
            out[8..8 + data_len].copy_from_slice(&value.data[..data_len]);
        }
        ZdsRequest::EventRead { max_events } => {
            if max_events == 0 || max_events > ZDS_MAX_EVENT_BATCH {
                return Err(ZdsProtocolError::InvalidPayload);
            }
            write_u16(out, 0, max_events);
        }
    }
    Ok(needed)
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
        encode_header(&mut frame, ZdsOpcode::Hello, ZDS_HEADER_LEN, 1).unwrap();
        frame[4] = 2;
        assert_eq!(decode_header(&frame), Err(ZdsProtocolError::UnsupportedVersion));
    }

    #[test]
    fn rejects_unknown_opcode_and_inexact_length() {
        let mut frame = [0u8; ZDS_HEADER_LEN];
        encode_header(&mut frame, ZdsOpcode::Hello, ZDS_HEADER_LEN, 1).unwrap();
        write_u16(&mut frame, 6, 99);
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

    #[test]
    fn request_payloads_round_trip_without_struct_layout_serialization() {
        let requests = [
            ZdsRequest::Hello,
            ZdsRequest::SurfaceCreate(ZdsSurfaceCreateRequest {
                x: 10, y: 20, width: 640, height: 480, format: 0, visible: true,
            }),
            ZdsRequest::SurfaceUpdate(ZdsSurfaceUpdateRequest {
                handle: 0x1020, x: 4, y: 8, width: 320, height: 200, visible: false,
            }),
            ZdsRequest::SurfaceDestroy { handle: 77 },
            ZdsRequest::FocusRequest { handle: 88 },
            ZdsRequest::EventRead { max_events: 16 },
            ZdsRequest::SurfacePixels(ZdsSurfacePixelsRequest {
                handle: 99, offset: 12, data_len: 4,
                data: { let mut bytes = [0u8; ZDS_MAX_PIXEL_WRITE_LEN]; bytes[..4].copy_from_slice(&[1, 2, 3, 4]); bytes },
            }),
        ];
        let opcodes = [
            ZdsOpcode::Hello, ZdsOpcode::SurfaceCreate, ZdsOpcode::SurfaceUpdate,
            ZdsOpcode::SurfaceDestroy, ZdsOpcode::FocusRequest, ZdsOpcode::EventRead,
            ZdsOpcode::SurfacePixels,
        ];
        let mut storage = [0u8; ZDS_MAX_MESSAGE_LEN - ZDS_HEADER_LEN];
        for (request, opcode) in requests.iter().copied().zip(opcodes.iter().copied()) {
            let len = encode_request_payload(request, &mut storage).unwrap();
            assert_eq!(decode_request(opcode, &storage[..len]).unwrap(), request);
        }
    }

    #[test]
    fn complete_request_frames_round_trip_and_reject_trailing_bytes() {
        let request = ZdsRequest::SurfaceCreate(ZdsSurfaceCreateRequest {
            x: 12, y: 24, width: 800, height: 600, format: 1, visible: true,
        });
        let mut frame = [0u8; ZDS_MAX_MESSAGE_LEN];
        let len = encode_request_frame(&mut frame, request, 0xfeed).unwrap();
        let decoded = decode_request_frame(&frame[..len]).unwrap();
        assert_eq!(decoded.header.request_id, 0xfeed);
        assert_eq!(decoded.header.opcode, ZdsOpcode::SurfaceCreate);
        assert_eq!(decoded.request, request);
        assert_eq!(
            decode_request_frame(&frame[..len + 1]),
            Err(ZdsProtocolError::InvalidLength)
        );
    }

    #[test]
    fn rejects_malformed_payloads_and_unauthorized_identity_fields() {
        let mut create = [0u8; SURFACE_CREATE_PAYLOAD_LEN];
        write_u32(&mut create, 8, 100);
        write_u32(&mut create, 12, 100);
        create[16] = 3;
        assert_eq!(decode_request(ZdsOpcode::SurfaceCreate, &create), Err(ZdsProtocolError::InvalidSurfaceFormat));
        create[16] = 0;
        create[17] = 2;
        assert_eq!(decode_request(ZdsOpcode::SurfaceCreate, &create), Err(ZdsProtocolError::InvalidRequestFlags));
        create[17] = 0;
        write_u32(&mut create, 0, u32::MAX);
        assert_eq!(decode_request(ZdsOpcode::SurfaceCreate, &create), Err(ZdsProtocolError::InvalidGeometry));
        assert_eq!(decode_request(ZdsOpcode::Hello, &[0]), Err(ZdsProtocolError::InvalidPayload));
        assert_eq!(decode_request(ZdsOpcode::Response, &[]), Err(ZdsProtocolError::ResponseIsNotRequest));
    }

    #[test]
    fn response_handle_and_event_batch_decoders_validate_payload_shapes() {
        let mut handle_frame = [0u8; ZDS_HEADER_LEN + 6];
        let handle_len = handle_frame.len();
        encode_header(&mut handle_frame, ZdsOpcode::Response, handle_len, 90).unwrap();
        write_u16(&mut handle_frame, ZDS_HEADER_LEN, 0);
        write_u32(&mut handle_frame, ZDS_HEADER_LEN + 2, 0x1234_5678);
        assert_eq!(
            decode_response_handle(&handle_frame),
            Ok((ZdsResponseHeader { request_id: 90, status: 0 }, 0x1234_5678)),
        );

        let mut event_frame = [0u8; ZDS_HEADER_LEN + 4 + ZDS_EVENT_WIRE_LEN];
        let event_len = event_frame.len();
        encode_header(&mut event_frame, ZdsOpcode::Response, event_len, 91).unwrap();
        write_u16(&mut event_frame, ZDS_HEADER_LEN, 0);
        write_u16(&mut event_frame, ZDS_HEADER_LEN + 2, 1);
        let event = ZDS_HEADER_LEN + 4;
        event_frame[event] = 8;
        event_frame[event + 1] = 1;
        write_u16(&mut event_frame, event + 2, 272);
        event_frame[event + 4..event + 8].copy_from_slice(&1i32.to_le_bytes());
        event_frame[event + 8..event + 12].copy_from_slice(&40i32.to_le_bytes());
        event_frame[event + 12..event + 16].copy_from_slice(&50i32.to_le_bytes());
        write_u32(&mut event_frame, event + 16, 777);
        write_u32(&mut event_frame, event + 20, 0xabcdef01);
        let mut out = [ZdsWireEvent::EMPTY; 2];
        let (header, count) = decode_event_response(&event_frame, &mut out).unwrap();
        assert_eq!(header.request_id, 91);
        assert_eq!(count, 1);
        assert_eq!(out[0].kind, 8);
        assert_eq!(out[0].code, 272);
        assert_eq!(out[0].x, 40);
        assert_eq!(out[0].y, 50);
        assert_eq!(out[0].sequence, 777);
        assert_eq!(out[0].surface_id, 0xabcdef01);

        assert_eq!(
            decode_event_response(&event_frame, &mut []),
            Err(ZdsProtocolError::InvalidResponsePayload),
        );
    }

    #[test]
    fn pixel_write_payloads_are_bounded_and_reject_empty_or_overflowing_ranges() {
        let mut payload = [0u8; 8 + ZDS_MAX_PIXEL_WRITE_LEN];
        write_u32(&mut payload, 0, 77);
        write_u32(&mut payload, 4, 12);
        payload[8..12].copy_from_slice(&[1, 2, 3, 4]);
        let decoded = decode_request(ZdsOpcode::SurfacePixels, &payload[..12]).unwrap();
        match decoded {
            ZdsRequest::SurfacePixels(value) => {
                assert_eq!(value.handle, 77);
                assert_eq!(value.offset, 12);
                assert_eq!(value.data_len, 4);
                assert_eq!(&value.data[..4], &[1, 2, 3, 4]);
            }
            _ => panic!("wrong request type"),
        }

        assert_eq!(
            decode_request(ZdsOpcode::SurfacePixels, &payload[..8]),
            Err(ZdsProtocolError::InvalidPayload),
        );
        write_u32(&mut payload, 4, u32::MAX - 1);
        assert_eq!(
            decode_request(ZdsOpcode::SurfacePixels, &payload[..12]),
            Err(ZdsProtocolError::InvalidPayload),
        );
        write_u32(&mut payload, 4, 0);
        assert_eq!(
            decode_request(ZdsOpcode::SurfacePixels, &payload),
            Ok(ZdsRequest::SurfacePixels(ZdsSurfacePixelsRequest {
                handle: 77,
                offset: 0,
                data_len: ZDS_MAX_PIXEL_WRITE_LEN as u16,
                data: {
                    let mut bytes = [0u8; ZDS_MAX_PIXEL_WRITE_LEN];
                    bytes.copy_from_slice(&payload[8..]);
                    bytes
                },
            })),
        );
    }

    #[test]
    fn rejects_invalid_handles_and_event_batch_sizes() {
        assert_eq!(decode_request(ZdsOpcode::SurfaceDestroy, &[0, 0, 0, 0]), Err(ZdsProtocolError::InvalidPayload));
        assert_eq!(decode_request(ZdsOpcode::FocusRequest, &[0, 0, 0, 0]), Err(ZdsProtocolError::InvalidPayload));
        assert_eq!(decode_request(ZdsOpcode::EventRead, &[0, 0]), Err(ZdsProtocolError::InvalidPayload));
        assert_eq!(decode_request(ZdsOpcode::EventRead, &[33, 0]), Err(ZdsProtocolError::InvalidPayload));
        let mut out = [0u8; 4];
        assert_eq!(encode_request_payload(ZdsRequest::SurfaceDestroy { handle: 0 }, &mut out), Err(ZdsProtocolError::InvalidPayload));
    }

    #[test]
    fn bounded_decoders_survive_truncation_and_single_bit_frame_mutations() {
        let requests = [
            ZdsRequest::Hello,
            ZdsRequest::SurfaceCreate(ZdsSurfaceCreateRequest {
                x: 3, y: 5, width: 640, height: 480, format: 0, visible: true,
            }),
            ZdsRequest::SurfaceUpdate(ZdsSurfaceUpdateRequest {
                handle: 0x1020, x: 7, y: 11, width: 320, height: 200, visible: false,
            }),
            ZdsRequest::SurfaceDestroy { handle: 77 },
            ZdsRequest::FocusRequest { handle: 88 },
            ZdsRequest::EventRead { max_events: 16 },
            ZdsRequest::SurfacePixels(ZdsSurfacePixelsRequest {
                handle: 99,
                offset: 12,
                data_len: 4,
                data: {
                    let mut bytes = [0u8; ZDS_MAX_PIXEL_WRITE_LEN];
                    bytes[..4].copy_from_slice(&[1, 2, 3, 4]);
                    bytes
                },
            }),
        ];

        for request in requests {
            let mut frame = [0u8; ZDS_MAX_MESSAGE_LEN];
            let len = encode_request_frame(&mut frame, request, 0xfeed).unwrap();

            // Every incomplete prefix must be rejected safely, without indexing
            // beyond the supplied frame.
            for prefix_len in 0..len {
                let _ = decode_request_frame(&frame[..prefix_len]);
            }

            // Exercise every bit in every header and payload byte. Mutations may
            // remain valid or be rejected, but must never panic or read out of bounds.
            for byte_index in 0..len {
                for bit in 0..8 {
                    let mut mutated = frame;
                    mutated[byte_index] ^= 1 << bit;
                    let _ = decode_request_frame(&mutated[..len]);
                }
            }
        }
    }

    #[test]
    fn event_response_decoder_survives_mutated_counts_and_payload_bytes() {
        let mut frame = [0u8; ZDS_HEADER_LEN + 4 + ZDS_EVENT_WIRE_LEN];
        let len = frame.len();
        encode_header(&mut frame, ZdsOpcode::Response, len, 123).unwrap();
        write_u16(&mut frame, ZDS_HEADER_LEN, 0);
        write_u16(&mut frame, ZDS_HEADER_LEN + 2, 1);
        let event = ZDS_HEADER_LEN + 4;
        frame[event] = 8;
        frame[event + 1] = 0;
        write_u16(&mut frame, event + 2, 30);
        write_u32(&mut frame, event + 16, 1);
        write_u32(&mut frame, event + 20, 42);

        for byte_index in 0..len {
            for bit in 0..8 {
                let mut mutated = frame;
                mutated[byte_index] ^= 1 << bit;
                let mut out = [ZdsWireEvent::EMPTY; ZDS_MAX_EVENT_RESPONSE_BATCH];
                let _ = decode_event_response(&mutated, &mut out);
                let _ = decode_response_handle(&mutated);
            }
        }
    }

}
