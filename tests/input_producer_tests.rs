#[path = "../core/input/mod.rs"]
mod input;
use input::producer::{InputProducerError, InputProducerHub, InputProducerPeer, INPUT_SERVICE_APP_ID};
use input::protocol::{encode, InputWireMessage};
use input::service::{InputDeviceKind, NormalizedInputEvent};
fn trusted_peer(pid: i32, generation: u32) -> InputProducerPeer {
    InputProducerPeer { pid, uid: 0, gid: 0, app_id: INPUT_SERVICE_APP_ID, process_generation: generation }
}
fn send(hub: &mut InputProducerHub, message: InputWireMessage) {
    let (frame, len) = encode(message).unwrap();
    let (consumed, complete) = hub.receive(&frame[..len]).unwrap();
    assert_eq!(consumed, len); assert!(complete);
}
#[test]
fn only_reserved_root_managed_producer_role_can_connect() {
    let mut hub = InputProducerHub::new();
    assert_eq!(hub.connect(InputProducerPeer { pid: 42, uid: 1000, gid: 0, app_id: INPUT_SERVICE_APP_ID, process_generation: 1 }), Err(InputProducerError::UntrustedPeer));
    assert_eq!(hub.connect(InputProducerPeer { pid: 42, uid: 0, gid: 0, app_id: 7, process_generation: 1 }), Err(InputProducerError::UntrustedPeer));
    assert_eq!(hub.connect(trusted_peer(42, 1)), Ok(()));
    assert_eq!(hub.connect(trusted_peer(43, 2)), Err(InputProducerError::AlreadyConnected));
}
#[test]
fn authenticated_stream_dispatches_source_lifecycle_and_events() {
    let mut hub = InputProducerHub::new(); hub.connect(trusted_peer(42, 9)).unwrap();
    send(&mut hub, InputWireMessage::SourceConnected { source_id: 0, kind: InputDeviceKind::Keyboard, generation: 100 });
    assert_eq!(hub.source_generation(0), Some(100));
    let event = NormalizedInputEvent { source_id: 0, source_generation: 100, kind: InputDeviceKind::Keyboard, seconds: 3, microseconds: 4, event_type: input::EV_KEY, code: 30, value: 1 };
    send(&mut hub, InputWireMessage::Event(event)); assert_eq!(hub.pop_event(), Some(event));
    send(&mut hub, InputWireMessage::SourceDisconnected { source_id: 0, kind: InputDeviceKind::Keyboard, generation: 100 });
    assert_eq!(hub.source_generation(0), None);
}
#[test]
fn stale_generation_and_kind_spoof_are_rejected() {
    let mut hub = InputProducerHub::new(); hub.connect(trusted_peer(42, 9)).unwrap();
    send(&mut hub, InputWireMessage::SourceConnected { source_id: 1, kind: InputDeviceKind::Pointer, generation: 10 });
    let stale = NormalizedInputEvent { source_id: 1, source_generation: 9, kind: InputDeviceKind::Pointer, seconds: 1, microseconds: 0, event_type: input::EV_REL, code: 0, value: 1 };
    let (frame, len) = encode(InputWireMessage::Event(stale)).unwrap();
    assert_eq!(hub.receive(&frame[..len]), Err(InputProducerError::Source(input::service::InputServiceError::StaleGeneration)));
    let spoofed = NormalizedInputEvent { kind: InputDeviceKind::Keyboard, ..stale };
    let (frame, len) = encode(InputWireMessage::Event(spoofed)).unwrap();
    assert_eq!(hub.receive(&frame[..len]), Err(InputProducerError::KindMismatch));
}
#[test]
fn producer_disconnect_retires_sources_and_requires_new_authentication() {
    let mut hub = InputProducerHub::new(); hub.connect(trusted_peer(42, 9)).unwrap();
    send(&mut hub, InputWireMessage::SourceConnected { source_id: 2, kind: InputDeviceKind::Touch, generation: 55 });
    assert_eq!(hub.disconnect(42, 8), Err(InputProducerError::UntrustedPeer));
    hub.disconnect(42, 9).unwrap(); assert_eq!(hub.source_generation(2), None);
    assert_eq!(hub.receive(&[]), Err(InputProducerError::NotConnected));
    hub.connect(trusted_peer(42, 10)).unwrap();
}
#[test]
fn source_generation_must_advance_across_reconnects() {
    let mut hub = InputProducerHub::new(); hub.connect(trusted_peer(42, 9)).unwrap();
    send(&mut hub, InputWireMessage::SourceConnected { source_id: 0, kind: InputDeviceKind::Keyboard, generation: 100 });
    send(&mut hub, InputWireMessage::SourceDisconnected { source_id: 0, kind: InputDeviceKind::Keyboard, generation: 100 });
    let replay = InputWireMessage::SourceConnected { source_id: 0, kind: InputDeviceKind::Keyboard, generation: 99 };
    let (frame, len) = encode(replay).unwrap();
    assert_eq!(hub.receive(&frame[..len]), Err(InputProducerError::Source(input::service::InputServiceError::StaleGeneration)));
    send(&mut hub, InputWireMessage::SourceConnected { source_id: 0, kind: InputDeviceKind::Keyboard, generation: 101 });
    assert_eq!(hub.source_generation(0), Some(101));
}
