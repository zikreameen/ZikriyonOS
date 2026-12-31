#[path = "../core/compositor/mod.rs"]
mod compositor;
mod sys {
    static mut TEST_BUFFER: [u8; 65_536] = [0; 65_536];
    pub unsafe fn mmap(_: usize, len: usize, _: usize, _: usize, _: isize, _: usize) -> isize {
        if len > 65_536 { return -12; }
        core::ptr::addr_of_mut!(TEST_BUFFER).cast::<u8>() as isize
    }
    pub unsafe fn munmap(_: *mut u8, _: usize) -> isize { 0 }
    pub const O_RDONLY: usize = 0;
    pub const O_WRONLY: usize = 1;
    pub const O_NONBLOCK: usize = 0x800;
    pub unsafe fn openat(_: *const u8, _: usize, _: usize) -> isize { -1 }
    pub unsafe fn close(_: isize) -> isize { 0 }
    pub unsafe fn read(_: isize, _: *mut u8, _: usize) -> isize { -1 }
    pub unsafe fn write(_: isize, _: *const u8, _: usize) -> isize { -1 }
    pub unsafe fn ioctl(_: isize, _: usize, _: usize) -> isize { -1 }
    pub unsafe fn mono_ms() -> u64 { 0 }
    pub unsafe fn sleep_ms(_: u64) {}
}
#[path = "../shell/zdm/mod.rs"]
mod zdm;
#[path = "../shell/zds/mod.rs"]
mod zds;

use compositor::Rect;
use zds::{ZdsEventKind, ZdsEventQueue, ZdsPixelFormat, ZdsServer};

#[test]
fn display_registration_rejects_stride_arithmetic_overflow() {
    let mut server = ZdsServer::new();
    assert!(!server.sync_display(
        0, u32::MAX, 768, u32::MAX, 32, ZdsPixelFormat::Bgra32, true,
    ));
    assert!(server.display(0).is_none());
}

#[test]
fn display_registration_validates_stride_format_and_primary_output() {
    let mut server = ZdsServer::new();
    assert!(server.sync_display(0, 640, 480, 2_560, 32, ZdsPixelFormat::Bgra32, true));
    assert!(server.display(0).unwrap().primary);
    assert!(server.sync_display(1, 1280, 720, 3_840, 24, ZdsPixelFormat::Bgr24, true));
    assert!(!server.display(0).unwrap().primary);
    assert!(server.display(1).unwrap().primary);
    assert!(server.disconnect_display(1));
    assert!(server.display(0).unwrap().primary);
    assert!(server.display(1).is_none());
    assert!(!server.sync_display(1, 1280, 720, 1_000, 24, ZdsPixelFormat::Bgr24, true));
    assert!(!server.sync_display(2, 100, 100, 400, 32, ZdsPixelFormat::Bgra32, false));
}

#[test]
fn display_registration_always_preserves_exactly_one_primary_output() {
    let mut server = ZdsServer::new();

    // A first output becomes primary even when the discovery source does not
    // nominate one explicitly.
    assert!(server.sync_display(0, 800, 600, 3_200, 32, ZdsPixelFormat::Bgra32, false));
    assert!(server.display(0).unwrap().primary);
    let initial_generation = server.display(0).unwrap().generation;

    // An unchanged discovery sample is idempotent and does not churn identity.
    assert!(server.sync_display(0, 800, 600, 3_200, 32, ZdsPixelFormat::Bgra32, false));
    assert_eq!(server.display(0).unwrap().generation, initial_generation);

    // Updating the existing primary without a primary hint must not leave the
    // topology with zero primary outputs, but a mode change gets a new generation.
    assert!(server.sync_display(0, 1024, 768, 4_096, 32, ZdsPixelFormat::Bgra32, false));
    assert!(server.display(0).unwrap().primary);
    assert_ne!(server.display(0).unwrap().generation, initial_generation);

    // A secondary output stays secondary while the existing primary is live.
    assert!(server.sync_display(1, 1280, 720, 5_120, 32, ZdsPixelFormat::Bgra32, false));
    assert!(server.display(0).unwrap().primary);
    assert!(!server.display(1).unwrap().primary);

    // Disconnecting the primary promotes the remaining connected output.
    assert!(server.disconnect_display(0));
    assert!(server.display(1).unwrap().primary);
    assert_eq!(
        (0..zds::MAX_ZDS_DISPLAYS)
            .filter(|id| server.display(*id).map(|display| display.primary).unwrap_or(false))
            .count(),
        1,
    );
}

#[test]
fn pointer_routing_targets_topmost_surface_and_keys_follow_focus() {
    let mut server = ZdsServer::new();
    assert!(server.sync_surface(
        11, 101, zds::MAX_ZDS_WM_SURFACES, Rect::new(0, 0, 100, 100), zds::MAX_ZDS_WM_SURFACES,
        ZdsPixelFormat::Bgra32, true, true,
    ));
    assert!(server.sync_surface(
        22, 202, zds::MAX_ZDS_WM_SURFACES + 1, Rect::new(50, 50, 100, 100), zds::MAX_ZDS_WM_SURFACES + 1,
        ZdsPixelFormat::Bgra32, true, false,
    ));
    assert_eq!(server.focused_surface(), 101);

    assert!(server.route_pointer(75, 75, 1, true));
    assert_eq!(server.focused_surface(), 202);
    assert!(server.route_key(30, true));

    let mut saw_pointer = false;
    let mut saw_key = false;
    while let Some(event) = server.pop_event() {
        if event.kind == ZdsEventKind::PointerButton {
            saw_pointer = event.client_id == 22 && event.surface_id == 202;
        }
        if event.kind == ZdsEventKind::Key {
            saw_key = event.client_id == 22 && event.surface_id == 202 && event.code == 30;
        }
    }
    assert!(saw_pointer);
    assert!(saw_key);
}

#[test]
fn unregistering_focused_surface_clears_focus_and_slot() {
    let mut server = ZdsServer::new();
    assert!(server.sync_surface(
        7, 77, zds::MAX_ZDS_WM_SURFACES, Rect::new(10, 10, 40, 40), zds::MAX_ZDS_WM_SURFACES,
        ZdsPixelFormat::Bgra32, true, true,
    ));
    assert_eq!(server.focused_surface(), 77);
    assert!(server.unregister_surface(77));
    assert_eq!(server.focused_surface(), 0);
    assert!(server.surface(zds::MAX_ZDS_WM_SURFACES).is_none());
    let mut saw_focus_lost = false;
    while let Some(event) = server.pop_event() {
        if event.kind == ZdsEventKind::FocusChanged && event.surface_id == 77 && event.value == 0 {
            saw_focus_lost = true;
        }
    }
    assert!(saw_focus_lost);
    assert!(!server.unregister_surface(77));
}

#[test]
fn duplicate_surface_ids_and_invalid_slots_are_rejected() {
    let mut server = ZdsServer::new();
    assert!(server.sync_surface(
        1, 55, 0, Rect::new(0, 0, 20, 20), 0,
        ZdsPixelFormat::Bgra32, true, false,
    ));
    assert!(!server.sync_surface(
        2, 55, 1, Rect::new(30, 30, 20, 20), 1,
        ZdsPixelFormat::Bgra32, true, false,
    ));
    assert!(!server.sync_surface(
        2, 66, zds::MAX_ZDS_SURFACES, Rect::new(30, 30, 20, 20), 1,
        ZdsPixelFormat::Bgra32, true, false,
    ));
}

#[test]
fn event_queue_overflow_is_bounded_and_counted() {
    let mut queue = ZdsEventQueue::new();
    for index in 0..zds::MAX_ZDS_EVENTS {
        let mut event = zds::ZdsEvent::EMPTY;
        event.kind = ZdsEventKind::Key;
        event.client_id = index as u32 + 1;
        event.surface_id = index as u32 + 101;
        assert!(queue.push(event));
    }
    let mut overflow = zds::ZdsEvent::EMPTY;
    overflow.kind = ZdsEventKind::Key;
    overflow.client_id = 999;
    overflow.surface_id = 9999;
    assert!(!queue.push(overflow));
    assert_eq!(queue.len(), zds::MAX_ZDS_EVENTS);
    assert_eq!(queue.dropped(), 1);
    assert!(queue.pop().is_some());
    assert_eq!(queue.len(), zds::MAX_ZDS_EVENTS - 1);
}

#[test]
fn invalid_focus_request_does_not_clear_current_focus() {
    let mut server = ZdsServer::new();
    assert!(server.sync_surface(
        9, 909, 0, Rect::new(0, 0, 30, 30), 0,
        ZdsPixelFormat::Bgra32, true, true,
    ));
    assert_eq!(server.focused_surface(), 909);
    assert!(!server.set_focus(123_456));
    assert_eq!(server.focused_surface(), 909);
    assert!(server.surface(0).unwrap().active);
}

#[test]
fn focus_event_queue_overflow_preserves_previous_focus_and_active_surface() {
    let mut server = ZdsServer::new();
    assert!(server.sync_surface(
        7, 701, zds::MAX_ZDS_WM_SURFACES, Rect::new(0, 0, 40, 40),
        zds::MAX_ZDS_WM_SURFACES, ZdsPixelFormat::Bgra32, true, false,
    ));
    assert!(server.sync_surface(
        7, 702, zds::MAX_ZDS_WM_SURFACES + 1, Rect::new(50, 0, 40, 40),
        zds::MAX_ZDS_WM_SURFACES + 1, ZdsPixelFormat::Bgra32, true, false,
    ));
    assert!(server.set_focus(701));
    // Two registration events plus the first focus event already occupy three
    // entries in this client's bounded event share.
    for _ in 0..(zds::MAX_ZDS_EVENTS_PER_CLIENT - 3) {
        assert!(server.route_key(30, true));
    }
    assert!(!server.set_focus(702));
    assert_eq!(server.focused_surface(), 701);
    assert!(server.surface(zds::MAX_ZDS_WM_SURFACES).unwrap().active);
    assert!(!server.surface(zds::MAX_ZDS_WM_SURFACES + 1).unwrap().active);
}

#[test]
fn surface_slot_cannot_be_reassigned_to_another_client() {
    let mut server = ZdsServer::new();
    assert!(server.sync_surface(
        1, 101, 0, Rect::new(0, 0, 20, 20), 0,
        ZdsPixelFormat::Bgra32, true, false,
    ));
    assert!(!server.sync_surface(
        2, 101, 0, Rect::new(0, 0, 20, 20), 0,
        ZdsPixelFormat::Bgra32, true, false,
    ));
    assert!(!server.sync_surface(
        1, 101, 0, Rect::new(0, 0, 20, 20), zds::MAX_ZDS_SURFACES,
        ZdsPixelFormat::Bgra32, true, false,
    ));
}

#[test]
fn pointer_motion_is_coalesced_to_latest_position() {
    let mut queue = ZdsEventQueue::new();
    let mut first = zds::ZdsEvent::EMPTY;
    first.kind = ZdsEventKind::PointerMove;
    first.client_id = 4;
    first.surface_id = 44;
    first.x = 10;
    assert!(queue.push(first));
    let mut latest = first;
    latest.x = 90;
    latest.y = 70;
    latest.sequence = 2;
    assert!(queue.push(latest));
    assert_eq!(queue.len(), 1);
    assert_eq!(queue.coalesced(), 1);
    let event = queue.pop().unwrap();
    assert_eq!(event.x, 90);
    assert_eq!(event.y, 70);
}

#[test]
fn critical_events_evict_stale_pointer_motion_before_overflow() {
    let mut queue = ZdsEventQueue::new();
    let mut motion = zds::ZdsEvent::EMPTY;
    motion.kind = ZdsEventKind::PointerMove;
    motion.client_id = 5;
    motion.surface_id = 55;
    assert!(queue.push(motion));
    for i in 1..zds::MAX_ZDS_EVENTS {
        let mut key = zds::ZdsEvent::EMPTY;
        key.kind = ZdsEventKind::Key;
        key.client_id = i as u32 + 100;
        key.surface_id = i as u32 + 200;
        key.code = i as u16;
        assert!(queue.push(key));
    }
    let mut button = zds::ZdsEvent::EMPTY;
    button.kind = ZdsEventKind::PointerButton;
    button.client_id = 5;
    button.surface_id = 55;
    button.code = 272;
    assert!(queue.push(button));
    assert_eq!(queue.len(), zds::MAX_ZDS_EVENTS);
    assert_eq!(queue.dropped(), 0);
    assert_eq!(queue.pop().unwrap().kind, ZdsEventKind::Key);
    let mut last = zds::ZdsEvent::EMPTY;
    while let Some(event) = queue.pop() { last = event; }
    assert_eq!(last.kind, ZdsEventKind::PointerButton);
}

#[test]
fn input_device_registry_tracks_keyboard_pointer_and_touch_lifecycle() {
    use zds::ZdsInputDeviceKind;
    let mut server = ZdsServer::new();
    assert!(server.sync_input_device(0, ZdsInputDeviceKind::Keyboard, true));
    assert!(server.sync_input_device(1, ZdsInputDeviceKind::Pointer, true));
    assert!(server.sync_input_device(2, ZdsInputDeviceKind::Touch, true));
    assert!(server.input_device(0).is_some());
    assert!(server.input_device(1).is_some());
    assert!(server.input_device(2).is_some());
    assert!(!server.sync_input_device(0, ZdsInputDeviceKind::Pointer, true));
    assert!(server.sync_input_device(1, ZdsInputDeviceKind::Pointer, false));
    assert!(server.input_device(1).is_none());
    assert!(!server.sync_input_device(zds::MAX_ZDS_INPUT_DEVICES as u8, ZdsInputDeviceKind::Touch, true));

    let mut connected = 0usize;
    let mut disconnected = 0usize;
    while let Some(event) = server.pop_event() {
        match event.kind {
            ZdsEventKind::InputDeviceConnected => connected += 1,
            ZdsEventKind::InputDeviceDisconnected => disconnected += 1,
            _ => {}
        }
    }
    // Device state is broadcast only to authenticated app clients.
    assert_eq!(connected, 0);
    assert_eq!(disconnected, 0);
}


#[test]
fn zds_registry_covers_disjoint_wm_and_app_surface_slot_ranges() {
    let mut server = ZdsServer::new();
    for slot in 0..zds::MAX_ZDS_SURFACES {
        assert!(server.sync_surface(
            100 + slot as u32,
            1000 + slot as u32,
            slot,
            Rect::new((slot as u32) * 4, 0, 20, 20),
            slot,
            ZdsPixelFormat::Bgra32,
            true,
            false,
        ));
    }
    assert_eq!(server.surface(zds::MAX_ZDS_WM_SURFACES).unwrap().wm_slot as usize, zds::MAX_ZDS_WM_SURFACES);
    assert_eq!(server.surface(zds::MAX_ZDS_SURFACES - 1).unwrap().wm_slot as usize, zds::MAX_ZDS_SURFACES - 1);
    assert!(!server.sync_surface(
        999, 9999, zds::MAX_ZDS_SURFACES,
        Rect::new(0, 0, 10, 10), 0, ZdsPixelFormat::Bgra32, true, false,
    ));
}


#[test]
fn zds_surface_registry_rejects_coordinate_overflow() {
    let mut server = ZdsServer::new();
    assert!(!server.sync_surface(
        7, 700, 7, Rect::new(u32::MAX - 2, 0, 10, 10), 7,
        ZdsPixelFormat::Bgra32, true, false,
    ));
    assert!(!server.sync_surface(
        7, 701, 8, Rect::new(0, u32::MAX - 2, 10, 10), 8,
        ZdsPixelFormat::Bgra32, true, false,
    ));
}


#[test]
fn pointer_routing_can_target_app_surfaces_in_expanded_registry() {
    let mut server = ZdsServer::new();
    assert!(server.sync_surface(
        10, 1010, zds::MAX_ZDS_WM_SURFACES,
        Rect::new(20, 20, 100, 100), 7,
        ZdsPixelFormat::Bgra32, true, false,
    ));
    assert!(server.sync_surface(
        20, 2020, zds::MAX_ZDS_SURFACES - 1,
        Rect::new(40, 40, 100, 100), 13,
        ZdsPixelFormat::Bgra32, true, false,
    ));
    assert_eq!(server.hit_test(60, 60).unwrap().surface_id, 2020);
    assert!(server.route_pointer(60, 60, 1, true));
    assert_eq!(server.focused_surface(), 2020);
    let mut target = None;
    while let Some(event) = server.pop_event() {
        if event.kind == ZdsEventKind::PointerButton {
            target = Some((event.client_id, event.surface_id));
        }
    }
    assert_eq!(target, Some((20, 2020)));
}


#[test]
fn pointer_capture_keeps_drag_and_release_with_original_app_surface() {
    let mut server = ZdsServer::new();
    assert!(server.sync_surface(
        11, 101, 0, Rect::new(0, 0, 40, 40), 0,
        ZdsPixelFormat::Bgra32, true, false,
    ));
    assert!(server.sync_surface(
        22, 202, zds::MAX_ZDS_WM_SURFACES,
        Rect::new(50, 50, 40, 40), 7,
        ZdsPixelFormat::Bgra32, true, false,
    ));
    assert!(server.route_pointer(60, 60, 1, true));
    assert_eq!(server.pointer_capture_slot(), Some(zds::MAX_ZDS_WM_SURFACES));

    assert!(server.route_pointer(10, 10, 0, false));
    assert!(server.route_pointer(10, 10, 1, false));
    assert_eq!(server.pointer_capture_slot(), None);

    let mut saw_move = false;
    let mut saw_release = false;
    while let Some(event) = server.pop_event() {
        if event.kind == ZdsEventKind::PointerMove {
            saw_move = event.client_id == 22 && event.surface_id == 202;
        }
        if event.kind == ZdsEventKind::PointerButton && event.value == 0 {
            saw_release = event.client_id == 22 && event.surface_id == 202;
        }
    }
    assert!(saw_move);
    assert!(saw_release);
}


#[test]
fn unregistering_a_surface_releases_its_pointer_capture() {
    let mut server = ZdsServer::new();
    assert!(server.sync_surface(
        22, 202, zds::MAX_ZDS_WM_SURFACES,
        Rect::new(10, 10, 40, 40), 7,
        ZdsPixelFormat::Bgra32, true, false,
    ));
    assert!(server.route_pointer(20, 20, 1, true));
    assert_eq!(server.pointer_capture_slot(), Some(zds::MAX_ZDS_WM_SURFACES));
    assert!(server.unregister_surface(202));
    assert_eq!(server.pointer_capture_slot(), None);
}


#[test]
fn legacy_wm_input_and_surface_sync_do_not_pollute_app_event_queue() {
    let mut server = ZdsServer::new();
    assert!(server.sync_surface(
        1, 1, 0, Rect::new(0, 0, 60, 40), 0,
        ZdsPixelFormat::Bgra32, true, true,
    ));
    assert_eq!(server.pending_events(), 0);
    assert!(server.route_pointer(10, 10, 1, true));
    assert!(server.route_pointer(10, 10, 1, false));
    assert!(server.route_key(30, true));
    assert_eq!(server.pending_events(), 0);
}


#[test]
fn hiding_a_surface_releases_its_pointer_capture() {
    let mut server = ZdsServer::new();
    let slot = zds::MAX_ZDS_WM_SURFACES;
    let bounds = Rect::new(10, 10, 40, 40);
    assert!(server.sync_surface(
        31, 301, slot, bounds, slot,
        ZdsPixelFormat::Bgra32, true, false,
    ));
    assert!(server.route_pointer(20, 20, 1, true));
    assert_eq!(server.pointer_capture_slot(), Some(slot));
    assert!(server.sync_surface(
        31, 301, slot, bounds, slot,
        ZdsPixelFormat::Bgra32, false, false,
    ));
    assert_eq!(server.pointer_capture_slot(), None);
}


#[test]
fn pointer_capture_keeps_drag_and_release_routed_to_original_surface() {
    let mut server = ZdsServer::new();
    assert!(server.sync_surface(
        11, 101, zds::MAX_ZDS_WM_SURFACES,
        Rect::new(0, 0, 40, 40), zds::MAX_ZDS_WM_SURFACES,
        ZdsPixelFormat::Bgra32, true, false,
    ));
    assert!(server.sync_surface(
        22, 202, zds::MAX_ZDS_WM_SURFACES + 1,
        Rect::new(50, 50, 40, 40), zds::MAX_ZDS_WM_SURFACES + 1,
        ZdsPixelFormat::Bgra32, true, false,
    ));
    // Ignore the initial SurfaceRegistered notifications; this test concerns
    // only pointer capture delivery after the press begins.
    while server.pop_event().is_some() {}

    assert!(server.route_pointer(10, 10, 1, true));
    assert_eq!(server.pointer_capture_slot(), Some(zds::MAX_ZDS_WM_SURFACES));

    // Drag outside the original surface and over another client. Capture keeps
    // the motion and matching release with the client that received the press.
    assert!(server.route_pointer(60, 60, 0, false));
    assert!(server.route_pointer(60, 60, 1, false));
    assert_eq!(server.pointer_capture_slot(), None);

    let mut saw_press = false;
    let mut saw_drag = false;
    let mut saw_release = false;
    while let Some(event) = server.pop_event() {
        assert_eq!(event.client_id, 11);
        assert_eq!(event.surface_id, 101);
        match event.kind {
            ZdsEventKind::PointerButton if event.value == 1 => saw_press = true,
            ZdsEventKind::PointerMove => saw_drag = true,
            ZdsEventKind::PointerButton if event.value == 0 => saw_release = true,
            _ => {}
        }
    }
    assert!(saw_press);
    assert!(saw_drag);
    assert!(saw_release);
}


#[test]
fn initial_display_state_includes_primary_selection() {
    let mut server = ZdsServer::new();
    assert!(server.sync_display(0, 1024, 768, 4096, 32, ZdsPixelFormat::Bgra32, true));
    assert!(server.sync_display(1, 1280, 720, 5120, 32, ZdsPixelFormat::Bgra32, false));

    assert_eq!(server.emit_initial_state_to_client(77), 2);
    let mut primary = None;
    let mut secondary = None;
    while let Some(event) = server.pop_event() {
        if event.client_id != 77 || event.kind != ZdsEventKind::DisplayConnected {
            continue;
        }
        match event.display_id {
            0 => primary = Some(event.value),
            1 => secondary = Some(event.value),
            _ => {}
        }
    }
    assert_eq!(primary, Some(1));
    assert_eq!(secondary, Some(0));
}

#[test]
fn primary_display_migration_notifies_clients_and_keeps_single_primary() {
    let mut server = ZdsServer::new();
    assert!(server.sync_surface(
        44, 440, zds::MAX_ZDS_WM_SURFACES,
        Rect::new(0, 0, 20, 20), zds::MAX_ZDS_WM_SURFACES,
        ZdsPixelFormat::Bgra32, true, true,
    ));
    while server.pop_event().is_some() {}

    assert!(server.sync_display(0, 800, 600, 3_200, 32, ZdsPixelFormat::Bgra32, true));
    assert!(server.sync_display(1, 1280, 720, 5_120, 32, ZdsPixelFormat::Bgra32, false));
    while server.pop_event().is_some() {}

    assert!(server.set_primary_display(1));
    assert!(!server.display(0).unwrap().primary);
    assert!(server.display(1).unwrap().primary);
    assert!(!server.set_primary_display(2));

    let mut old_demoted = false;
    let mut new_promoted = false;
    while let Some(event) = server.pop_event() {
        if event.kind == ZdsEventKind::DisplayChanged && event.display_id == 0 && event.value == 0 {
            old_demoted = true;
        }
        if event.kind == ZdsEventKind::DisplayChanged && event.display_id == 1 && event.value == 1 {
            new_promoted = true;
        }
    }
    assert!(old_demoted);
    assert!(new_promoted);
}


#[test]
fn stale_input_device_generation_is_rejected_after_reconnect() {
    use zds::ZdsInputDeviceKind;
    let mut server = ZdsServer::new();
    assert!(server.sync_surface(
        31, 310, zds::MAX_ZDS_WM_SURFACES,
        Rect::new(0, 0, 30, 30), zds::MAX_ZDS_WM_SURFACES,
        ZdsPixelFormat::Bgra32, true, true,
    ));
    while server.pop_event().is_some() {}

    assert!(server.sync_input_device(0, ZdsInputDeviceKind::Keyboard, true));
    let old_generation = server.input_device(0).unwrap().generation;
    assert!(server.route_key_from_device(0, old_generation, 30, true));
    assert!(server.sync_input_device(0, ZdsInputDeviceKind::Keyboard, false));
    assert!(server.sync_input_device(0, ZdsInputDeviceKind::Keyboard, true));
    let new_generation = server.input_device(0).unwrap().generation;
    assert_ne!(old_generation, new_generation);
    assert!(!server.route_key_from_device(0, old_generation, 31, true));
    assert!(server.route_key_from_device(0, new_generation, 32, true));

    let mut codes = [0u16; 4];
    let mut count = 0usize;
    while let Some(event) = server.pop_event() {
        if event.kind == ZdsEventKind::Key && count < codes.len() {
            codes[count] = event.code;
            count += 1;
        }
    }
    assert_eq!(&codes[..count], &[30, 32]);

    assert!(server.sync_input_device(1, ZdsInputDeviceKind::Pointer, true));
    let old_pointer_generation = server.input_device(1).unwrap().generation;
    assert!(server.route_pointer_from_device(1, old_pointer_generation, 5, 5, 1, true));
    assert!(server.pointer_capture_slot().is_some());
    assert!(server.sync_input_device(1, ZdsInputDeviceKind::Pointer, false));
    assert_eq!(server.pointer_capture_slot(), None);
    assert!(server.sync_input_device(1, ZdsInputDeviceKind::Pointer, true));
    let new_pointer_generation = server.input_device(1).unwrap().generation;
    assert_ne!(old_pointer_generation, new_pointer_generation);
    assert!(!server.route_pointer_from_device(1, old_pointer_generation, 5, 5, 1, true));
    assert!(server.route_pointer_from_device(1, new_pointer_generation, 5, 5, 1, true));
}


#[test]
fn connecting_a_new_primary_notifies_clients_of_the_demoted_output() {
    let mut server = ZdsServer::new();
    assert!(server.sync_surface(
        55, 550, zds::MAX_ZDS_WM_SURFACES,
        Rect::new(0, 0, 20, 20), zds::MAX_ZDS_WM_SURFACES,
        ZdsPixelFormat::Bgra32, true, true,
    ));
    while server.pop_event().is_some() {}

    assert!(server.sync_display(0, 800, 600, 3_200, 32, ZdsPixelFormat::Bgra32, true));
    while server.pop_event().is_some() {}
    assert!(server.sync_display(1, 1280, 720, 5_120, 32, ZdsPixelFormat::Bgra32, true));
    assert!(!server.display(0).unwrap().primary);
    assert!(server.display(1).unwrap().primary);

    let mut old_demoted = false;
    let mut new_connected_primary = false;
    while let Some(event) = server.pop_event() {
        if event.kind == ZdsEventKind::DisplayChanged && event.display_id == 0 && event.value == 0 {
            old_demoted = true;
        }
        if event.kind == ZdsEventKind::DisplayConnected && event.display_id == 1 && event.value == 1 {
            new_connected_primary = true;
        }
    }
    assert!(old_demoted);
    assert!(new_connected_primary);
}

#[test]
fn display_disconnect_is_idempotent_and_secondary_removal_preserves_primary() {
    let mut server = ZdsServer::new();
    assert!(server.sync_display(0, 1024, 768, 4096, 32, ZdsPixelFormat::Bgra32, true));
    assert!(server.sync_display(1, 1280, 720, 5120, 32, ZdsPixelFormat::Bgra32, false));

    let primary_generation = server.display(0).unwrap().generation;
    let secondary_generation = server.display(1).unwrap().generation;
    assert!(!server.display(1).unwrap().primary);

    // Removing a secondary must not disturb the primary output's identity.
    assert!(server.disconnect_display(1));
    assert!(server.display(0).unwrap().primary);
    assert_eq!(server.display(0).unwrap().generation, primary_generation);
    assert!(server.display(1).is_none());

    // A duplicate disconnect is rejected rather than emitting a second
    // lifecycle transition for an already absent output.
    assert!(!server.disconnect_display(1));

    // Reconnection is a fresh lifecycle and must not reuse the old generation.
    assert!(server.sync_display(1, 1280, 720, 5120, 32, ZdsPixelFormat::Bgra32, false));
    assert_ne!(server.display(1).unwrap().generation, secondary_generation);
    assert!(server.display(0).unwrap().primary);
    assert!(!server.display(1).unwrap().primary);
}
