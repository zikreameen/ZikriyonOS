//! Bounded ZIN1 input-producer wire contract.
//!
//! This is a codec only. It deliberately does not open sockets or claim that
//! zik-inputd is running. A future PID 1-authenticated transport will carry
//! these fixed-size messages after role authorization.

use super::service::{InputDeviceKind, NormalizedInputEvent};

pub const ZIN_MAGIC: [u8; 4] = *b"ZIN1";
pub const ZIN_VERSION: u16 = 1;
pub const ZIN_HEADER_LEN: usize = 12;
pub const ZIN_SOURCE_FRAME_LEN: usize = 20;
pub const ZIN_EVENT_FRAME_LEN: usize = 40;
pub const ZIN_MAX_FRAME_LEN: usize = ZIN_EVENT_FRAME_LEN;

const OP_SOURCE_CONNECTED: u16 = 1;
const OP_SOURCE_DISCONNECTED: u16 = 2;
const OP_INPUT_EVENT: u16 = 3;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum InputWireError {
    InvalidLength,
    BadMagic,
    UnsupportedVersion,
    UnknownOpcode,
    InvalidSource,
    InvalidKind,
    InvalidGeneration,
    InvalidTimestamp,
    ReservedBytes,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum InputWireMessage {
    SourceConnected { source_id: u8, kind: InputDeviceKind, generation: u32 },
    SourceDisconnected { source_id: u8, kind: InputDeviceKind, generation: u32 },
    Event(NormalizedInputEvent),
}

fn kind_to_wire(kind: InputDeviceKind) -> u8 {
    match kind {
        InputDeviceKind::Keyboard => 1,
        InputDeviceKind::Pointer => 2,
        InputDeviceKind::Touch => 3,
    }
}

fn kind_from_wire(value: u8) -> Result<InputDeviceKind, InputWireError> {
    match value {
        1 => Ok(InputDeviceKind::Keyboard),
        2 => Ok(InputDeviceKind::Pointer),
        3 => Ok(InputDeviceKind::Touch),
        _ => Err(InputWireError::InvalidKind),
    }
}

fn put_u16(out: &mut [u8], at: usize, value: u16) {
    out[at..at + 2].copy_from_slice(&value.to_le_bytes());
}
fn put_u32(out: &mut [u8], at: usize, value: u32) {
    out[at..at + 4].copy_from_slice(&value.to_le_bytes());
}
fn put_i32(out: &mut [u8], at: usize, value: i32) {
    out[at..at + 4].copy_from_slice(&value.to_le_bytes());
}
fn put_i64(out: &mut [u8], at: usize, value: i64) {
    out[at..at + 8].copy_from_slice(&value.to_le_bytes());
}
fn get_u16(input: &[u8], at: usize) -> u16 {
    u16::from_le_bytes([input[at], input[at + 1]])
}
fn get_u32(input: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([input[at], input[at + 1], input[at + 2], input[at + 3]])
}
fn get_i32(input: &[u8], at: usize) -> i32 {
    i32::from_le_bytes([input[at], input[at + 1], input[at + 2], input[at + 3]])
}
fn get_i64(input: &[u8], at: usize) -> i64 {
    i64::from_le_bytes(input[at..at + 8].try_into().expect("fixed frame range"))
}

fn header(out: &mut [u8; ZIN_MAX_FRAME_LEN], opcode: u16, length: usize) {
    out[0..4].copy_from_slice(&ZIN_MAGIC);
    put_u16(out, 4, ZIN_VERSION);
    put_u16(out, 6, opcode);
    put_u32(out, 8, length as u32);
}

/// Encode one complete source lifecycle or normalized event frame.
pub fn encode(message: InputWireMessage) -> Result<([u8; ZIN_MAX_FRAME_LEN], usize), InputWireError> {
    let mut out = [0u8; ZIN_MAX_FRAME_LEN];
    match message {
        InputWireMessage::SourceConnected { source_id, kind, generation }
        | InputWireMessage::SourceDisconnected { source_id, kind, generation } => {
            if source_id as usize >= super::service::MAX_INPUT_SOURCES {
                return Err(InputWireError::InvalidSource);
            }
            if generation == 0 { return Err(InputWireError::InvalidGeneration); }
            let opcode = if matches!(message, InputWireMessage::SourceConnected { .. }) {
                OP_SOURCE_CONNECTED
            } else { OP_SOURCE_DISCONNECTED };
            header(&mut out, opcode, ZIN_SOURCE_FRAME_LEN);
            out[12] = source_id;
            out[13] = kind_to_wire(kind);
            put_u32(&mut out, 16, generation);
            Ok((out, ZIN_SOURCE_FRAME_LEN))
        }
        InputWireMessage::Event(event) => {
            if event.source_id as usize >= super::service::MAX_INPUT_SOURCES {
                return Err(InputWireError::InvalidSource);
            }
            if event.source_generation == 0 {
                return Err(InputWireError::InvalidGeneration);
            }
            if event.seconds < 0 || !(0..1_000_000).contains(&event.microseconds) {
                return Err(InputWireError::InvalidTimestamp);
            }
            header(&mut out, OP_INPUT_EVENT, ZIN_EVENT_FRAME_LEN);
            out[12] = event.source_id;
            out[13] = kind_to_wire(event.kind);
            put_u32(&mut out, 16, event.source_generation);
            put_i64(&mut out, 20, event.seconds);
            put_i32(&mut out, 28, event.microseconds as i32);
            put_u16(&mut out, 32, event.event_type);
            put_u16(&mut out, 34, event.code);
            put_i32(&mut out, 36, event.value);
            Ok((out, ZIN_EVENT_FRAME_LEN))
        }
    }
}

/// Decode exactly one complete ZIN1 frame. Trailing bytes are never ignored.
pub fn decode(frame: &[u8]) -> Result<InputWireMessage, InputWireError> {
    if frame.len() < ZIN_HEADER_LEN { return Err(InputWireError::InvalidLength); }
    if frame[0..4] != ZIN_MAGIC { return Err(InputWireError::BadMagic); }
    if get_u16(frame, 4) != ZIN_VERSION { return Err(InputWireError::UnsupportedVersion); }
    let opcode = get_u16(frame, 6);
    let declared = get_u32(frame, 8) as usize;
    if declared != frame.len() { return Err(InputWireError::InvalidLength); }
    if frame.len() != ZIN_SOURCE_FRAME_LEN && frame.len() != ZIN_EVENT_FRAME_LEN {
        return Err(InputWireError::InvalidLength);
    }
    if frame[14] != 0 || frame[15] != 0 { return Err(InputWireError::ReservedBytes); }
    let source_id = frame[12];
    if source_id as usize >= super::service::MAX_INPUT_SOURCES {
        return Err(InputWireError::InvalidSource);
    }
    let kind = kind_from_wire(frame[13])?;
    let generation = get_u32(frame, 16);
    if generation == 0 { return Err(InputWireError::InvalidGeneration); }
    match opcode {
        OP_SOURCE_CONNECTED | OP_SOURCE_DISCONNECTED => {
            if frame.len() != ZIN_SOURCE_FRAME_LEN { return Err(InputWireError::InvalidLength); }
            if frame[20..].iter().any(|b| *b != 0) { return Err(InputWireError::ReservedBytes); }
            if opcode == OP_SOURCE_CONNECTED {
                Ok(InputWireMessage::SourceConnected { source_id, kind, generation })
            } else {
                Ok(InputWireMessage::SourceDisconnected { source_id, kind, generation })
            }
        }
        OP_INPUT_EVENT => {
            if frame.len() != ZIN_EVENT_FRAME_LEN { return Err(InputWireError::InvalidLength); }
            let seconds = get_i64(frame, 20);
            let microseconds = get_i32(frame, 28);
            if seconds < 0 || !(0..1_000_000).contains(&microseconds) {
                return Err(InputWireError::InvalidTimestamp);
            }
            Ok(InputWireMessage::Event(NormalizedInputEvent {
                source_id, source_generation: generation, kind, seconds, microseconds: microseconds as i64,
                event_type: get_u16(frame, 32), code: get_u16(frame, 34), value: get_i32(frame, 36),
            }))
        }
        _ => Err(InputWireError::UnknownOpcode),
    }
}


/// Incremental decoder for a nonblocking byte-stream transport.
///
/// One call emits at most one frame. Bytes after that frame remain with the
/// caller (the returned consumed count identifies the exact boundary), which
/// lets a poll loop handle fragmented and coalesced AF_UNIX stream writes
/// without allocation or silently dropping a second message.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum InputStreamError {
    InvalidFrameLength,
    InvalidFrame(InputWireError),
    OutputBufferTooSmall,
}

pub struct InputStreamDecoder {
    buffer: [u8; ZIN_MAX_FRAME_LEN],
    used: usize,
    expected: usize,
}

impl InputStreamDecoder {
    pub const fn new() -> Self {
        Self { buffer: [0; ZIN_MAX_FRAME_LEN], used: 0, expected: 0 }
    }

    pub const fn buffered_len(&self) -> usize { self.used }

    pub fn reset(&mut self) {
        self.buffer = [0; ZIN_MAX_FRAME_LEN];
        self.used = 0;
        self.expected = 0;
    }

    /// Consume bytes until one complete frame is available or input is exhausted.
    /// Returns (bytes_consumed, Some(frame_len)) for a completed frame, or
    /// (bytes_consumed, None) when more bytes are needed.
    pub fn feed(
        &mut self,
        input: &[u8],
        output: &mut [u8],
    ) -> Result<(usize, Option<usize>), InputStreamError> {
        let mut consumed = 0usize;
        while consumed < input.len() {
            if self.used == self.buffer.len() {
                self.reset();
                return Err(InputStreamError::InvalidFrameLength);
            }
            self.buffer[self.used] = input[consumed];
            self.used += 1;
            consumed += 1;

            if self.used == ZIN_HEADER_LEN {
                let declared = get_u32(&self.buffer, 8) as usize;
                if declared != ZIN_SOURCE_FRAME_LEN && declared != ZIN_EVENT_FRAME_LEN {
                    self.reset();
                    return Err(InputStreamError::InvalidFrameLength);
                }
                self.expected = declared;
            }

            if self.expected != 0 && self.used == self.expected {
                if output.len() < self.expected {
                    self.reset();
                    return Err(InputStreamError::OutputBufferTooSmall);
                }
                if let Err(error) = decode(&self.buffer[..self.expected]) {
                    self.reset();
                    return Err(InputStreamError::InvalidFrame(error));
                }
                output[..self.expected].copy_from_slice(&self.buffer[..self.expected]);
                let frame_len = self.expected;
                self.reset();
                return Ok((consumed, Some(frame_len)));
            }
        }
        Ok((consumed, None))
    }
}
