#[path = "../core/compositor/mod.rs"]
mod compositor;
mod sys {
    static mut TEST_BUFFER: [u8; 65_536] = [0; 65_536];
    pub unsafe fn mmap(_: usize, len: usize, _: usize, _: usize, _: isize, _: usize) -> isize {
        if len > 65_536 { return -12; }
        core::ptr::addr_of_mut!(TEST_BUFFER).cast::<u8>() as isize
    }
    pub unsafe fn munmap(_: *mut u8, _: usize) -> isize { 0 }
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
        11, 101, 0, Rect::new(0, 0, 40, 40), 0,
        ZdsPixelFormat::Bgra32, true, false,
    ));
    assert!(server.sync_surface(
        22, 202, 1, Rect::new(50, 50, 40, 40), 1,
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
        33, 303, 0, Rect::new(0, 0, 50, 50), 0,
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
        11, 101, 0, Rect::new(0, 0, 40, 40), 0,
        ZdsPixelFormat::Bgra32, true, false,
    ));
    assert!(server.sync_surface(
        22, 202, 1, Rect::new(50, 50, 40, 40), 1,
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
