#[path = "../core/input/mod.rs"]
mod input;

use input::protocol::{decode, encode, InputWireError, InputWireMessage};
use input::service::{InputDeviceKind, NormalizedInputEvent};

#[test]
fn source_lifecycle_frames_round_trip_with_generation() {
    let connected = InputWireMessage::SourceConnected {
        source_id: 2, kind: InputDeviceKind::Touch, generation: 41,
    };
    let (bytes, len) = encode(connected).unwrap();
    assert_eq!(len, 20);
    assert_eq!(decode(&bytes[..len]), Ok(connected));

    let disconnected = InputWireMessage::SourceDisconnected {
        source_id: 2, kind: InputDeviceKind::Touch, generation: 41,
    };
    let (bytes, len) = encode(disconnected).unwrap();
    assert_eq!(decode(&bytes[..len]), Ok(disconnected));
}

#[test]
fn normalized_keyboard_pointer_and_touch_events_round_trip() {
    for kind in [InputDeviceKind::Keyboard, InputDeviceKind::Pointer, InputDeviceKind::Touch] {
        let event = NormalizedInputEvent {
            source_id: 1, source_generation: 9, kind, seconds: 1234,
            microseconds: 999_999, event_type: 1, code: 30, value: -1,
        };
        let message = InputWireMessage::Event(event);
        let (bytes, len) = encode(message).unwrap();
        assert_eq!(len, 40);
        assert_eq!(decode(&bytes[..len]), Ok(message));
    }
}

#[test]
fn decoder_rejects_bad_magic_version_length_opcode_and_reserved_bytes() {
    let message = InputWireMessage::SourceConnected {
        source_id: 0, kind: InputDeviceKind::Keyboard, generation: 1,
    };
    let (bytes, len) = encode(message).unwrap();
    let mut bad = bytes;
    bad[0] ^= 1;
    assert_eq!(decode(&bad[..len]), Err(InputWireError::BadMagic));
    let mut bad = bytes;
    bad[4] = 2;
    assert_eq!(decode(&bad[..len]), Err(InputWireError::UnsupportedVersion));
    assert_eq!(decode(&bytes[..len - 1]), Err(InputWireError::InvalidLength));
    let mut bad = bytes;
    bad[6] = 99;
    assert_eq!(decode(&bad[..len]), Err(InputWireError::UnknownOpcode));
    let mut bad = bytes;
    bad[14] = 1;
    assert_eq!(decode(&bad[..len]), Err(InputWireError::ReservedBytes));
}

#[test]
fn encoder_and_decoder_reject_invalid_source_kind_generation_and_timestamp() {
    let invalid_source = InputWireMessage::SourceConnected {
        source_id: 3, kind: InputDeviceKind::Keyboard, generation: 1,
    };
    assert_eq!(encode(invalid_source), Err(InputWireError::InvalidSource));
    let invalid_generation = InputWireMessage::SourceConnected {
        source_id: 0, kind: InputDeviceKind::Keyboard, generation: 0,
    };
    assert_eq!(encode(invalid_generation), Err(InputWireError::InvalidGeneration));

    let event = NormalizedInputEvent {
        source_id: 0, source_generation: 1, kind: InputDeviceKind::Keyboard,
        seconds: 1, microseconds: 1_000_000, event_type: 1, code: 1, value: 1,
    };
    assert_eq!(encode(InputWireMessage::Event(event)), Err(InputWireError::InvalidTimestamp));

    let message = InputWireMessage::SourceConnected {
        source_id: 0, kind: InputDeviceKind::Keyboard, generation: 1,
    };
    let (mut bytes, len) = encode(message).unwrap();
    bytes[13] = 99;
    assert_eq!(decode(&bytes[..len]), Err(InputWireError::InvalidKind));
    let mut bytes = encode(message).unwrap().0;
    bytes[16..20].fill(0);
    assert_eq!(decode(&bytes[..len]), Err(InputWireError::InvalidGeneration));
}

#[test]
fn event_decoder_rejects_invalid_timestamp_and_nonzero_reserved_bytes() {
    let event = NormalizedInputEvent {
        source_id: 0, source_generation: 7, kind: InputDeviceKind::Pointer,
        seconds: 1, microseconds: 10, event_type: 2, code: 0, value: 4,
    };
    let (mut bytes, len) = encode(InputWireMessage::Event(event)).unwrap();
    bytes[28..32].copy_from_slice(&1_000_000i32.to_le_bytes());
    assert_eq!(decode(&bytes[..len]), Err(InputWireError::InvalidTimestamp));
    bytes[28..32].copy_from_slice(&10i32.to_le_bytes());
    bytes[14] = 1;
    assert_eq!(decode(&bytes[..len]), Err(InputWireError::ReservedBytes));
}
