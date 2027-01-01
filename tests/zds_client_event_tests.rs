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
use zds::{ZdsPixelFormat, ZdsServer};

#[test]
fn client_event_drain_isolated_and_preserves_other_clients() {
    let mut server = ZdsServer::new();
    assert!(server.sync_surface(
        11, 101, zds::MAX_ZDS_WM_SURFACES, Rect::new(0, 0, 40, 40), zds::MAX_ZDS_WM_SURFACES,
        ZdsPixelFormat::Bgra32, true, false,
    ));
    assert!(server.sync_surface(
        22, 202, zds::MAX_ZDS_WM_SURFACES + 1, Rect::new(50, 50, 40, 40), zds::MAX_ZDS_WM_SURFACES + 1,
        ZdsPixelFormat::Bgra32, true, false,
    ));
    assert!(server.route_pointer(10, 10, 1, true));
    assert!(server.route_pointer(60, 60, 1, true));

    let mut received = [zds::ZdsEvent::EMPTY; 8];
    let count = server.drain_client_events(22, &mut received);
    assert!(count >= 1);
    for event in received.iter().take(count) {
        assert_eq!(event.client_id, 22);
    }

    let mut remaining = 0usize;
    while let Some(event) = server.pop_event() {
        assert_ne!(event.client_id, 22);
        remaining += 1;
    }
    assert!(remaining >= 1);
}

#[test]
fn client_event_drain_respects_output_capacity_without_dropping_events() {
    let mut server = ZdsServer::new();
    assert!(server.sync_surface(
        33, 303, zds::MAX_ZDS_WM_SURFACES, Rect::new(0, 0, 50, 50), zds::MAX_ZDS_WM_SURFACES,
        ZdsPixelFormat::Bgra32, true, true,
    ));
    assert!(server.route_key(30, true));
    assert!(server.route_key(30, false));

    let mut one = [zds::ZdsEvent::EMPTY; 1];
    let mut total = 0usize;
    assert!(server.pending_events() >= 2);
    while server.pending_events() != 0 {
        let drained = server.drain_client_events(33, &mut one);
        assert_eq!(drained, 1);
        total += drained;
    }
    assert_eq!(total, 4);
}


#[test]
fn disconnect_cleanup_discards_only_retired_clients_pending_events() {
    let mut server = ZdsServer::new();
    assert!(server.sync_surface(
        11, 101, zds::MAX_ZDS_WM_SURFACES, Rect::new(0, 0, 40, 40), zds::MAX_ZDS_WM_SURFACES,
        ZdsPixelFormat::Bgra32, true, false,
    ));
    assert!(server.sync_surface(
        22, 202, zds::MAX_ZDS_WM_SURFACES + 1, Rect::new(50, 50, 40, 40), zds::MAX_ZDS_WM_SURFACES + 1,
        ZdsPixelFormat::Bgra32, true, false,
    ));
    assert!(server.route_pointer(10, 10, 1, true));
    assert!(server.route_pointer(60, 60, 1, true));

    let removed = server.discard_client_events(11);
    assert!(removed >= 1);
    let mut remaining = 0usize;
    while let Some(event) = server.pop_event() {
        assert_eq!(event.client_id, 22);
        remaining += 1;
    }
    assert!(remaining >= 1);
    assert_eq!(server.discard_client_events(0), 0);
}


#[test]
fn event_queue_coalesces_motion_and_evicts_motion_before_critical_events() {
    let mut queue = zds::ZdsEventQueue::new();
    let motion = |x: i32| zds::ZdsEvent {
        kind: zds::ZdsEventKind::PointerMove,
        client_id: 1,
        surface_id: 10,
        display_id: 0,
        code: 0,
        value: 0,
        x,
        y: x,
        sequence: x as u32,
    };
    assert!(queue.push(motion(1)));
    assert!(queue.push(motion(2)));
    assert_eq!(queue.len(), 1);
    assert_eq!(queue.coalesced(), 1);
    assert_eq!(queue.pop().unwrap().x, 2);

    let key = |code: u16| zds::ZdsEvent {
        kind: zds::ZdsEventKind::Key,
        client_id: code as u32 + 10,
        surface_id: code as u32 + 110,
        display_id: 0,
        code,
        value: 1,
        x: 0,
        y: 0,
        sequence: code as u32,
    };
    for code in 0..(zds::MAX_ZDS_EVENTS - 1) {
        assert!(queue.push(key(code as u16)));
    }
    assert!(queue.push(motion(3)));
    assert_eq!(queue.len(), zds::MAX_ZDS_EVENTS);
    assert!(queue.push(key(999)));
    assert_eq!(queue.len(), zds::MAX_ZDS_EVENTS);
    assert_eq!(queue.dropped(), 0);

    let mut saw_critical = false;
    let mut saw_motion = false;
    while let Some(event) = queue.pop() {
        saw_critical |= event.kind == zds::ZdsEventKind::Key && event.code == 999;
        saw_motion |= event.kind == zds::ZdsEventKind::PointerMove;
    }
    assert!(saw_critical);
    assert!(!saw_motion);

    for code in 0..zds::MAX_ZDS_EVENTS {
        assert!(queue.push(key(code as u16)));
    }
    assert!(!queue.push(key(1000)));
    assert_eq!(queue.dropped(), 1);
}


#[test]
fn event_queue_limits_noisy_clients_without_blocking_other_clients() {
    let mut queue = zds::ZdsEventQueue::new();
    let key = |client_id: u32, code: u16| zds::ZdsEvent {
        kind: zds::ZdsEventKind::Key,
        client_id,
        surface_id: client_id + 100,
        display_id: 0,
        code,
        value: 1,
        x: 0,
        y: 0,
        sequence: code as u32,
    };
    for code in 0..zds::MAX_ZDS_EVENTS_PER_CLIENT {
        assert!(queue.push(key(1, code as u16)));
    }
    assert!(!queue.push(key(1, 99)));
    assert!(queue.push(key(2, 1)));
    assert_eq!(queue.len(), zds::MAX_ZDS_EVENTS_PER_CLIENT + 1);

    let mut second_client_seen = false;
    while let Some(event) = queue.pop() {
        second_client_seen |= event.client_id == 2;
    }
    assert!(second_client_seen);

    let mut same_client = zds::ZdsEventQueue::new();
    for code in 0..(zds::MAX_ZDS_EVENTS_PER_CLIENT - 1) {
        assert!(same_client.push(key(7, code as u16)));
    }
    let mut stale_motion = key(7, 200);
    stale_motion.kind = zds::ZdsEventKind::PointerMove;
    assert!(same_client.push(stale_motion));
    assert!(same_client.push(key(7, 201)));
    assert_eq!(same_client.len(), zds::MAX_ZDS_EVENTS_PER_CLIENT);
    while let Some(event) = same_client.pop() {
        assert_ne!(event.kind, zds::ZdsEventKind::PointerMove);
    }
}

#[test]
fn pointer_motion_coalescing_never_reorders_input_transitions() {
    let mut queue = zds::ZdsEventQueue::new();
    let motion = |x: i32, surface_id: u32| zds::ZdsEvent {
        kind: zds::ZdsEventKind::PointerMove,
        client_id: 7,
        surface_id,
        display_id: 0,
        code: 0,
        value: 0,
        x,
        y: x,
        sequence: x as u32,
    };
    let button = zds::ZdsEvent {
        kind: zds::ZdsEventKind::PointerButton,
        client_id: 7,
        surface_id: 10,
        display_id: 0,
        code: 1,
        value: 1,
        x: 2,
        y: 2,
        sequence: 2,
    };
    let other_client = zds::ZdsEvent {
        client_id: 8,
        surface_id: 20,
        ..button
    };

    assert!(queue.push(motion(1, 10)));
    assert!(queue.push(other_client));
    assert!(queue.push(button));
    assert!(queue.push(motion(3, 10)));
    assert_eq!(queue.len(), 4);
    assert_eq!(queue.coalesced(), 0);
    assert_eq!(queue.pop().unwrap().x, 1);
    assert_eq!(queue.pop().unwrap().client_id, 8);
    assert_eq!(queue.pop().unwrap().kind, zds::ZdsEventKind::PointerButton);
    assert_eq!(queue.pop().unwrap().x, 3);

    assert!(queue.push(motion(4, 10)));
    assert!(queue.push(other_client));
    assert!(queue.push(motion(5, 10)));
    assert_eq!(queue.len(), 2);
    assert_eq!(queue.coalesced(), 1);
    assert_eq!(queue.pop().unwrap().x, 5);
    assert_eq!(queue.pop().unwrap().client_id, 8);
}

#[test]
fn center_pointer_is_routed_to_full_vga_input_surface() {
    let mut server = ZdsServer::new();
    assert!(server.sync_surface(
        44,
        404,
        zds::MAX_ZDS_WM_SURFACES,
        Rect::new(1, 0, 640, 480),
        zds::MAX_ZDS_WM_SURFACES,
        ZdsPixelFormat::Bgra32,
        true,
        true,
    ));

    // QEMU initializes the WM pointer at the framebuffer center. This
    // transparent input surface must cover that point in common VGA modes.
    assert!(server.route_pointer(320, 240, 272, true));

    let mut events = [zds::ZdsEvent::EMPTY; 8];
    let count = server.drain_client_events(44, &mut events);
    assert!(events.iter().take(count).any(|event| {
        event.kind == zds::ZdsEventKind::PointerButton
            && event.surface_id == 404
            && event.code == 272
            && event.value == 1
            && event.x == 320
            && event.y == 240
    }));
}
