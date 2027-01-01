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
    assert_eq!(consumed, len); assert!(complete.is_some());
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


#[test]
fn producer_stream_accepts_fragmented_and_coalesced_frames() {
    let mut hub = InputProducerHub::new();
    hub.connect(trusted_peer(42, 12)).unwrap();
    let connected = InputWireMessage::SourceConnected {
        source_id: 0, kind: InputDeviceKind::Keyboard, generation: 500,
    };
    let event = NormalizedInputEvent {
        source_id: 0, source_generation: 500, kind: InputDeviceKind::Keyboard,
        seconds: 8, microseconds: 9, event_type: input::EV_KEY, code: 30, value: 1,
    };
    let (a, alen) = encode(connected).unwrap();
    let (b, blen) = encode(InputWireMessage::Event(event)).unwrap();

    let (used, decoded) = hub.receive(&a[..5]).unwrap();
    assert_eq!(used, 5);
    assert_eq!(decoded, None);
    let mut joined = [0u8; 80];
    joined[..alen - 5].copy_from_slice(&a[5..alen]);
    joined[alen - 5..alen - 5 + blen].copy_from_slice(&b[..blen]);

    let (used_first, first) = hub.receive(&joined).unwrap();
    assert_eq!(used_first, alen - 5);
    assert_eq!(first, Some(connected));
    let (used_second, second) = hub.receive(&joined[used_first..alen - 5 + blen]).unwrap();
    assert_eq!(used_second, blen);
    assert_eq!(second, Some(InputWireMessage::Event(event)));
    assert_eq!(hub.pop_event(), Some(event));
}

#[test]
fn producer_generation_comparison_handles_u32_wraparound() {
    let mut hub = InputProducerHub::new();
    hub.connect(trusted_peer(42, 13)).unwrap();
    send(&mut hub, InputWireMessage::SourceConnected {
        source_id: 0, kind: InputDeviceKind::Keyboard, generation: u32::MAX,
    });
    send(&mut hub, InputWireMessage::SourceDisconnected {
        source_id: 0, kind: InputDeviceKind::Keyboard, generation: u32::MAX,
    });
    send(&mut hub, InputWireMessage::SourceConnected {
        source_id: 0, kind: InputDeviceKind::Keyboard, generation: 1,
    });
    assert_eq!(hub.source_generation(0), Some(1));
    send(&mut hub, InputWireMessage::SourceDisconnected {
        source_id: 0, kind: InputDeviceKind::Keyboard, generation: 1,
    });
    let replay = InputWireMessage::SourceConnected {
        source_id: 0, kind: InputDeviceKind::Keyboard, generation: u32::MAX,
    };
    let (frame, len) = encode(replay).unwrap();
    assert_eq!(
        hub.receive(&frame[..len]),
        Err(InputProducerError::Source(input::service::InputServiceError::StaleGeneration))
    );
}


#[test]
fn new_authenticated_process_incarnation_resets_source_generation_namespace() {
    let mut hub = InputProducerHub::new();
    hub.connect(trusted_peer(42, 9)).unwrap();
    send(&mut hub, InputWireMessage::SourceConnected {
        source_id: 0, kind: InputDeviceKind::Keyboard, generation: 100,
    });
    hub.disconnect(42, 9).unwrap();

    // A different PID 1 process generation is a new trusted producer instance.
    hub.connect(trusted_peer(43, 10)).unwrap();
    send(&mut hub, InputWireMessage::SourceConnected {
        source_id: 0, kind: InputDeviceKind::Keyboard, generation: 1,
    });
    assert_eq!(hub.source_generation(0), Some(1));
}

#[test]
fn same_authenticated_process_reconnect_must_advance_source_generation() {
    let mut hub = InputProducerHub::new();
    hub.connect(trusted_peer(42, 9)).unwrap();
    send(&mut hub, InputWireMessage::SourceConnected {
        source_id: 0, kind: InputDeviceKind::Keyboard, generation: 100,
    });
    hub.disconnect(42, 9).unwrap();
    hub.connect(trusted_peer(42, 9)).unwrap();

    let replay = InputWireMessage::SourceConnected {
        source_id: 0, kind: InputDeviceKind::Keyboard, generation: 100,
    };
    let (frame, len) = encode(replay).unwrap();
    assert_eq!(
        hub.receive(&frame[..len]),
        Err(InputProducerError::Source(input::service::InputServiceError::StaleGeneration))
    );
    send(&mut hub, InputWireMessage::SourceConnected {
        source_id: 0, kind: InputDeviceKind::Keyboard, generation: 101,
    });
    assert_eq!(hub.source_generation(0), Some(101));
}


#[test]
fn normalized_producer_events_map_to_explicit_zds_actions() {
    use input::producer::{classify_input_event, InputRouteAction};
    let base = NormalizedInputEvent {
        source_id: 0, source_generation: 7, kind: InputDeviceKind::Keyboard,
        seconds: 1, microseconds: 0, event_type: input::EV_KEY, code: 30, value: 1,
    };
    assert_eq!(
        classify_input_event(base),
        Some(InputRouteAction::Key { source_id: 0, code: 30, pressed: true })
    );
    let pointer_move = NormalizedInputEvent {
        source_id: 1, kind: InputDeviceKind::Pointer, event_type: input::EV_REL,
        code: 0, value: 4, ..base
    };
    assert_eq!(
        classify_input_event(pointer_move),
        Some(InputRouteAction::PointerMove { source_id: 1 })
    );
    let pointer_button = NormalizedInputEvent {
        source_id: 1, kind: InputDeviceKind::Pointer, event_type: input::EV_KEY,
        code: 273, value: 0, ..base
    };
    assert_eq!(
        classify_input_event(pointer_button),
        Some(InputRouteAction::PointerButton { source_id: 1, button: 273, pressed: false })
    );
    let touch_move = NormalizedInputEvent {
        source_id: 2, kind: InputDeviceKind::Touch, event_type: input::EV_ABS,
        code: 1, value: 500, ..base
    };
    assert_eq!(
        classify_input_event(touch_move),
        Some(InputRouteAction::TouchMove { source_id: 2 })
    );
    let touch_button = NormalizedInputEvent {
        source_id: 2, kind: InputDeviceKind::Touch, event_type: input::EV_KEY,
        code: 330, value: 1, ..base
    };
    assert_eq!(
        classify_input_event(touch_button),
        Some(InputRouteAction::TouchButton { source_id: 2, pressed: true })
    );
    let tablet_button = NormalizedInputEvent {
        source_id: 2, kind: InputDeviceKind::Touch, event_type: input::EV_KEY,
        code: 272, value: 1, ..base
    };
    assert_eq!(
        classify_input_event(tablet_button),
        Some(InputRouteAction::TouchButton { source_id: 2, pressed: true })
    );
    let unsupported = NormalizedInputEvent { event_type: input::EV_REL, ..base };
    assert_eq!(classify_input_event(unsupported), None);
}
