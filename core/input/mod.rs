//! Linux x86_64 evdev input-event ABI boundary.
//!
//! This module only decodes records. It does not open device nodes, discover
//! hardware, own file descriptors, or claim to be a standalone input service.

pub mod service;
pub mod protocol;
pub mod producer;

pub const EVDEV_EVENT64_SIZE: usize = 24;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct EvdevEvent64 {
    pub seconds: i64,
    pub microseconds: i64,
    pub event_type: u16,
    pub code: u16,
    pub value: i32,
}

impl EvdevEvent64 {
    /// Decode exactly one Linux x86_64 input_event record.
    /// Short, oversized, and invalid-microsecond records are rejected.
    pub fn decode(bytes: &[u8]) -> Option<Self> {
        if bytes.len() != EVDEV_EVENT64_SIZE {
            return None;
        }
        let seconds = i64::from_ne_bytes(bytes[0..8].try_into().ok()?);
        let microseconds = i64::from_ne_bytes(bytes[8..16].try_into().ok()?);
        if !(0..1_000_000).contains(&microseconds) {
            return None;
        }
        Some(Self {
            seconds,
            microseconds,
            event_type: u16::from_ne_bytes(bytes[16..18].try_into().ok()?),
            code: u16::from_ne_bytes(bytes[18..20].try_into().ok()?),
            value: i32::from_ne_bytes(bytes[20..24].try_into().ok()?),
        })
    }
}

pub const EV_SYN: u16 = 0;
pub const EV_KEY: u16 = 1;
pub const EV_REL: u16 = 2;
pub const EV_ABS: u16 = 3;
