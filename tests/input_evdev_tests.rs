#[path = "../core/input/mod.rs"]
mod input;

use input::{EvdevEvent64, EVDEV_EVENT64_SIZE, EV_ABS, EV_KEY, EV_REL};

fn record(event_type: u16, code: u16, value: i32) -> [u8; EVDEV_EVENT64_SIZE] {
    let mut bytes = [0u8; EVDEV_EVENT64_SIZE];
    bytes[0..8].copy_from_slice(&12i64.to_ne_bytes());
    bytes[8..16].copy_from_slice(&3456i64.to_ne_bytes());
    bytes[16..18].copy_from_slice(&event_type.to_ne_bytes());
    bytes[18..20].copy_from_slice(&code.to_ne_bytes());
    bytes[20..24].copy_from_slice(&value.to_ne_bytes());
    bytes
}

#[test]
fn decodes_key_press_release_and_repeat_values() {
    for value in [0, 1, 2] {
        let bytes = record(EV_KEY, 30, value);
        let event = EvdevEvent64::decode(&bytes).unwrap();
        assert_eq!((event.event_type, event.code, event.value), (EV_KEY, 30, value));
        assert_eq!((event.seconds, event.microseconds), (12, 3456));
    }
}

#[test]
fn decodes_relative_and_absolute_motion_records() {
    let rel = EvdevEvent64::decode(&record(EV_REL, 0, -17)).unwrap();
    let abs = EvdevEvent64::decode(&record(EV_ABS, 1, 4095)).unwrap();
    assert_eq!((rel.event_type, rel.code, rel.value), (EV_REL, 0, -17));
    assert_eq!((abs.event_type, abs.code, abs.value), (EV_ABS, 1, 4095));
}

#[test]
fn rejects_short_and_oversized_records() {
    let bytes = record(EV_KEY, 30, 1);
    assert!(EvdevEvent64::decode(&bytes[..23]).is_none());
    let mut oversized = bytes.to_vec();
    oversized.push(0);
    assert!(EvdevEvent64::decode(&oversized).is_none());
}

#[test]
fn rejects_invalid_microsecond_field() {
    let mut bytes = record(EV_KEY, 30, 1);
    bytes[8..16].copy_from_slice(&1_000_000i64.to_ne_bytes());
    assert!(EvdevEvent64::decode(&bytes).is_none());
    bytes[8..16].copy_from_slice(&(-1i64).to_ne_bytes());
    assert!(EvdevEvent64::decode(&bytes).is_none());
}
