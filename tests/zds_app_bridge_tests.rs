#[path = "../core/compositor/mod.rs"]
mod compositor;

mod sys {
    use core::sync::atomic::{AtomicUsize, Ordering};
    static mut TEST_BUFFER: [u8; 16_777_216] = [0; 16_777_216];
    static NEXT_OFFSET: AtomicUsize = AtomicUsize::new(0);

    pub unsafe fn mmap(
        _addr: usize,
        len: usize,
        _prot: usize,
        _flags: usize,
        _fd: isize,
        _off: usize,
    ) -> isize {
        let aligned = len.saturating_add(4095) & !4095;
        let offset = NEXT_OFFSET.fetch_add(aligned.max(4096), Ordering::Relaxed);
        if offset.checked_add(len).map(|end| end > 16_777_216).unwrap_or(true) {
            return -12;
        }
        core::ptr::addr_of_mut!(TEST_BUFFER).cast::<u8>().add(offset) as isize
    }

    pub unsafe fn munmap(_addr: *mut u8, _len: usize) -> isize { 0 }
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
use zds::bridge::{ZdsAppSurfaceBridge, ZdsSurfaceBridgeError};
use zds::capability::ZdsSurfaceGrant;
use zds::ZdsServer;

fn screen() -> zdm::ZdmManager {
    let mut manager = zdm::ZdmManager::new();
    manager.set_screen_size(320, 240);
    manager
}

#[test]
fn bridge_creates_lease_bound_surface_and_enforces_client_ownership() {
    let mut bridge = ZdsAppSurfaceBridge::new();
    let mut manager = screen();
    let mut server = ZdsServer::new();
    let bounds = Rect::new(20, 30, 80, 60);
    let grant = bridge.create(&mut manager, &mut server, 41, 7, 9, bounds, true).unwrap();

    assert_eq!(bridge.active_surfaces(), 1);
    assert_eq!(grant.client_id, 41);
    assert_eq!(grant.app_id, 7);
    assert_eq!(grant.process_generation, 9);
    assert_eq!(grant.wm_slot as usize, zdm::ZDM_APP_SURFACE_START);
    assert!(manager.owns_app_slot(zdm::ZdmAppSlotLease {
        client_id: grant.client_id,
        process_generation: grant.process_generation,
        slot: grant.wm_slot,
        generation: grant.slot_generation,
    }));
    assert!(server.surface(grant.wm_slot as usize).is_some());
    let surface = manager.get(grant.wm_slot as usize).unwrap();
    assert!(surface.visible && surface.is_allocated());

    bridge.write_pixels(&mut manager, 41, 7, 9, grant.surface_id, 0, &[9, 8, 7, 255]).unwrap();
    let buffer = manager.get(grant.wm_slot as usize).unwrap();
    assert_eq!(unsafe { core::slice::from_raw_parts(buffer.buffer, 4) }, &[9, 8, 7, 255]);

    assert_eq!(
        bridge.write_pixels(&mut manager, 42, 7, 9, grant.surface_id, 0, &[1, 2, 3, 4]),
        Err(ZdsSurfaceBridgeError::NotOwner),
    );
    assert_eq!(
        bridge.update(&mut manager, &mut server, 42, 7, 9, grant.surface_id, bounds, true),
        Err(ZdsSurfaceBridgeError::NotOwner),
    );
    assert_eq!(
        bridge.destroy(&mut manager, &mut server, 42, 7, 9, grant.surface_id),
        Err(ZdsSurfaceBridgeError::NotOwner),
    );
    assert_eq!(
        bridge.focus(&mut manager, &mut server, 41, 99, 9, grant.surface_id),
        Err(ZdsSurfaceBridgeError::NotOwner),
    );
    assert_eq!(
        bridge.write_pixels(&mut manager, 41, 7, 10, grant.surface_id, 0, &[1, 2, 3, 4]),
        Err(ZdsSurfaceBridgeError::NotOwner),
    );
}

#[test]
fn bridge_updates_focuses_destroys_and_prevents_stale_lease_reuse() {
    let mut bridge = ZdsAppSurfaceBridge::new();
    let mut manager = screen();
    let mut server = ZdsServer::new();
    let original = Rect::new(10, 10, 60, 50);
    let grant = bridge.create(&mut manager, &mut server, 11, 3, 4, original, true).unwrap();

    let moved = Rect::new(40, 30, 70, 60);
    bridge.update(&mut manager, &mut server, 11, 3, 4, grant.surface_id, moved, true).unwrap();
    assert_eq!(server.surface(grant.wm_slot as usize).unwrap().bounds, moved);
    let resized = manager.get(grant.wm_slot as usize).unwrap();
    assert_eq!(resized.buffer_width, moved.width);
    assert_eq!(resized.buffer_height, moved.height);
    assert_eq!(resized.stride, moved.width * 4);
    bridge.focus(&mut manager, &mut server, 11, 3, 4, grant.surface_id).unwrap();
    assert_eq!(server.focused_surface(), grant.surface_id);
    assert!(manager.get(grant.wm_slot as usize).unwrap().active);

    bridge.destroy(&mut manager, &mut server, 11, 3, 4, grant.surface_id).unwrap();
    assert_eq!(bridge.active_surfaces(), 0);
    assert!(server.surface(grant.wm_slot as usize).is_none());
    let retired = manager.get(grant.wm_slot as usize).unwrap();
    assert!(!retired.visible && !retired.active);
    assert_eq!(unsafe { core::slice::from_raw_parts(retired.buffer, 4) }, &[0, 0, 0, 0]);

    assert_eq!(
        bridge.write_pixels(&mut manager, 11, 3, 4, grant.surface_id, 0, &[1, 2, 3, 4]),
        Err(ZdsSurfaceBridgeError::NotOwner),
    );
    let smaller = Rect::new(2, 3, 20, 15);
    let replacement = bridge.create(&mut manager, &mut server, 22, 5, 6, smaller, true).unwrap();
    assert_eq!(replacement.wm_slot, grant.wm_slot);
    assert_ne!(replacement.slot_generation, grant.slot_generation);
    let replacement_surface = manager.get(replacement.wm_slot as usize).unwrap();
    assert_eq!(replacement_surface.buffer_width, smaller.width);
    assert_eq!(replacement_surface.buffer_height, smaller.height);
    assert_eq!(replacement_surface.stride, smaller.width * 4);
}

#[test]
fn bridge_disconnect_retires_only_the_exiting_process_and_its_events() {
    let mut bridge = ZdsAppSurfaceBridge::new();
    let mut manager = screen();
    let mut server = ZdsServer::new();
    let first_bounds = Rect::new(0, 0, 30, 30);
    let other_bounds = Rect::new(50, 50, 30, 30);
    let first = bridge.create(&mut manager, &mut server, 31, 4, 8, first_bounds, true).unwrap();
    let other = bridge.create(&mut manager, &mut server, 32, 5, 9, other_bounds, true).unwrap();
    assert!(server.route_pointer(10, 10, 1, true));
    assert!(server.route_pointer(60, 60, 1, true));

    let mut retired = [ZdsSurfaceGrant::EMPTY; zds::MAX_ZDS_SURFACES - zds::MAX_ZDS_WM_SURFACES];
    let count = bridge.disconnect(&mut manager, &mut server, 31, 8, &mut retired);
    assert_eq!(count, 1);
    assert_eq!(retired[0].surface_id, first.surface_id);
    assert!(server.surface(first.wm_slot as usize).is_none());
    assert!(server.surface(other.wm_slot as usize).is_some());
    assert_eq!(bridge.active_surfaces(), 1);
    while let Some(event) = server.pop_event() {
        assert_eq!(event.client_id, 32);
    }
}

#[test]
fn bridge_exhausts_exactly_seven_app_slots_without_touching_wm_slots() {
    let mut bridge = ZdsAppSurfaceBridge::new();
    let mut manager = screen();
    let mut server = ZdsServer::new();
    let bounds = Rect::new(1, 1, 20, 20);
    for index in 0..zdm::MAX_ZDM_APP_SURFACES {
        let grant = bridge.create(
            &mut manager, &mut server, index as u32 + 1, index as u16 + 1,
            index as u32 + 10, bounds, false,
        ).unwrap();
        assert_eq!(grant.wm_slot as usize, zdm::ZDM_APP_SURFACE_START + index);
    }
    assert_eq!(bridge.active_surfaces(), zdm::MAX_ZDM_APP_SURFACES);
    assert_eq!(
        bridge.create(&mut manager, &mut server, 99, 99, 99, bounds, false),
        Err(ZdsSurfaceBridgeError::NoSlots),
    );
    for slot in 0..zdm::MAX_ZDM_WM_SURFACES {
        assert!(!manager.get(slot).unwrap().visible);
    }
}


#[test]
fn bridge_event_reads_require_client_capability_and_preserve_other_clients() {
    let mut bridge = ZdsAppSurfaceBridge::new();
    let mut manager = screen();
    let mut server = ZdsServer::new();
    let first = bridge.create(
        &mut manager, &mut server, 51, 6, 12, Rect::new(0, 0, 30, 30), true,
    ).unwrap();
    let second = bridge.create(
        &mut manager, &mut server, 52, 7, 13, Rect::new(60, 60, 30, 30), true,
    ).unwrap();
    assert!(server.route_pointer(10, 10, 1, true));
    assert!(server.route_pointer(70, 70, 1, true));
    assert!(server.sync_display(0, 320, 240, 1280, 32, zds::ZdsPixelFormat::Bgra32, true));

    let mut first_events = [zds::ZdsEvent::EMPTY; 8];
    let first_count = bridge.read_events(&mut server, 51, 6, 12, &mut first_events).unwrap();
    assert!(first_count >= 1);
    for event in first_events.iter().take(first_count) {
        assert_eq!(event.client_id, 51);
    }
    assert!(first_events.iter().take(first_count).any(|event| event.kind == zds::ZdsEventKind::DisplayConnected));

    let mut second_events = [zds::ZdsEvent::EMPTY; 8];
    let second_count = bridge.read_events(&mut server, 52, 7, 13, &mut second_events).unwrap();
    assert!(second_count >= 1);
    for event in second_events.iter().take(second_count) {
        assert_eq!(event.client_id, 52);
    }
    assert!(second_events.iter().take(second_count).any(|event| event.kind == zds::ZdsEventKind::DisplayConnected));

    let mut denied = [zds::ZdsEvent::EMPTY; 8];
    assert_eq!(
        bridge.read_events(&mut server, 99, 99, 99, &mut denied),
        Err(ZdsSurfaceBridgeError::PermissionDenied),
    );
    assert_ne!(first.surface_id, second.surface_id);
}


#[test]
fn focusing_an_app_raises_it_in_both_zds_routing_and_zdm_composition() {
    let mut bridge = ZdsAppSurfaceBridge::new();
    let mut manager = screen();
    let mut server = ZdsServer::new();
    let bounds = Rect::new(20, 20, 80, 60);
    let first = bridge.create(&mut manager, &mut server, 61, 8, 21, bounds, true).unwrap();
    let second = bridge.create(&mut manager, &mut server, 62, 9, 22, bounds, true).unwrap();

    let mut before = [0usize; zdm::MAX_ZDM_APP_SURFACES];
    let before_count = manager.app_surface_order(&mut before);
    assert_eq!(before_count, 2);
    assert_eq!(before[1], second.wm_slot as usize);

    bridge.focus(&mut manager, &mut server, 61, 8, 21, first.surface_id).unwrap();

    let mut after = [0usize; zdm::MAX_ZDM_APP_SURFACES];
    let after_count = manager.app_surface_order(&mut after);
    assert_eq!(after_count, 2);
    assert_eq!(after[1], first.wm_slot as usize);
    assert_eq!(
        server.surface(first.wm_slot as usize).unwrap().z_index,
        server.surface(second.wm_slot as usize).unwrap().z_index + 1,
    );
}


#[test]
fn stale_process_disconnect_cannot_revoke_replacement_generation() {
    let mut bridge = ZdsAppSurfaceBridge::new();
    let mut manager = screen();
    let mut server = ZdsServer::new();
    let bounds = Rect::new(5, 5, 40, 40);
    let old = bridge.create(&mut manager, &mut server, 71, 10, 100, bounds, true).unwrap();

    let mut retired = [ZdsSurfaceGrant::EMPTY; zds::MAX_ZDS_SURFACES - zds::MAX_ZDS_WM_SURFACES];
    assert_eq!(bridge.disconnect(&mut manager, &mut server, 71, 100, &mut retired), 1);

    let replacement = bridge.create(&mut manager, &mut server, 71, 10, 101, bounds, true).unwrap();
    assert_eq!(replacement.wm_slot, old.wm_slot);
    assert_ne!(replacement.slot_generation, old.slot_generation);

    assert_eq!(bridge.disconnect(&mut manager, &mut server, 71, 100, &mut retired), 0);
    assert!(bridge.lookup(replacement.surface_id).is_some());
    assert!(manager.owns_app_slot(zdm::ZdmAppSlotLease {
        client_id: replacement.client_id,
        process_generation: replacement.process_generation,
        slot: replacement.wm_slot,
        generation: replacement.slot_generation,
    }));
    assert_eq!(
        bridge.destroy(&mut manager, &mut server, 71, 10, 100, old.surface_id),
        Err(ZdsSurfaceBridgeError::NotOwner),
    );
}


#[test]
fn pointer_focus_is_mirrored_into_zdm_app_composition_order() {
    let mut bridge = ZdsAppSurfaceBridge::new();
    let mut manager = screen();
    let mut server = ZdsServer::new();
    let bounds = Rect::new(30, 30, 80, 60);
    let first = bridge.create(&mut manager, &mut server, 81, 11, 31, bounds, true).unwrap();
    let second = bridge.create(&mut manager, &mut server, 82, 12, 32, bounds, true).unwrap();

    assert!(server.route_pointer(40, 40, 1, true));
    assert_eq!(server.focused_surface(), second.surface_id);
    assert!(bridge.sync_focus(&mut manager, &server));

    let mut order = [0usize; zdm::MAX_ZDM_APP_SURFACES];
    let count = manager.app_surface_order(&mut order);
    assert_eq!(count, 2);
    assert_eq!(order[count - 1], second.wm_slot as usize);
    assert_ne!(first.surface_id, second.surface_id);
}


#[test]
fn legacy_wm_and_app_windows_share_one_global_z_order() {
    let mut bridge = ZdsAppSurfaceBridge::new();
    let mut manager = screen();
    let mut server = ZdsServer::new();
    let bounds = Rect::new(20, 20, 80, 60);
    assert!(unsafe { manager.sync_surface(0, "WM Window", bounds, 0, true, true) });
    assert!(server.sync_surface(
        1, 1, 0, bounds, 0, zds::ZdsPixelFormat::Bgra32, true, true,
    ));
    let app = bridge.create(&mut manager, &mut server, 91, 13, 41, bounds, true).unwrap();
    assert!(app.surface_id >= 0x8000_0000);

    let mut order = [0usize; zdm::MAX_ZDM_SURFACES];
    let count = manager.compositor_order(&mut order);
    assert_eq!(count, 2);
    assert_eq!(order[count - 1], app.wm_slot as usize);
    assert_eq!(server.hit_test(30, 30).unwrap().surface_id, app.surface_id);

    assert!(server.set_focus(1));
    assert!(server.raise_surface(1));
    assert!(bridge.sync_focus(&mut manager, &server));
    let count = manager.compositor_order(&mut order);
    assert_eq!(count, 2);
    assert_eq!(order[count - 1], 0);
    assert_eq!(server.hit_test(30, 30).unwrap().surface_id, 1);
}


#[test]
fn first_app_surface_receives_initial_display_and_input_device_state() {
    let mut bridge = ZdsAppSurfaceBridge::new();
    let mut manager = screen();
    let mut server = ZdsServer::new();
    assert!(server.sync_display(0, 320, 240, 1280, 32, zds::ZdsPixelFormat::Bgra32, true));
    assert!(server.sync_input_device(0, zds::ZdsInputDeviceKind::Keyboard, true));
    assert!(server.sync_input_device(1, zds::ZdsInputDeviceKind::Pointer, true));
    assert_eq!(server.pending_events(), 0);

    let _grant = bridge.create(
        &mut manager, &mut server, 101, 14, 51, Rect::new(10, 10, 40, 30), false,
    ).unwrap();
    let mut events = [zds::ZdsEvent::EMPTY; 8];
    let count = bridge.read_events(&mut server, 101, 14, 51, &mut events).unwrap();
    assert_eq!(count, 3);
    assert!(events[..count].iter().all(|event| event.client_id == 101));
    assert!(events[..count].iter().any(|event| event.kind == zds::ZdsEventKind::DisplayConnected));
    assert_eq!(
        events[..count].iter().filter(|event| event.kind == zds::ZdsEventKind::InputDeviceConnected).count(),
        2,
    );
}


#[test]
fn showing_a_hidden_app_surface_raises_it_in_the_global_window_stack() {
    let mut bridge = ZdsAppSurfaceBridge::new();
    let mut manager = screen();
    let mut server = ZdsServer::new();
    let bounds = Rect::new(20, 20, 80, 60);
    let first = bridge.create(&mut manager, &mut server, 111, 15, 61, bounds, true).unwrap();
    let second = bridge.create(&mut manager, &mut server, 112, 16, 62, bounds, false).unwrap();

    let mut order = [0usize; zdm::MAX_ZDM_SURFACES];
    let count = manager.compositor_order(&mut order);
    assert_eq!(count, 1);
    assert_eq!(order[0], first.wm_slot as usize);

    bridge.update(&mut manager, &mut server, 112, 16, 62, second.surface_id, bounds, true).unwrap();
    let count = manager.compositor_order(&mut order);
    assert_eq!(count, 2);
    assert_eq!(order[count - 1], second.wm_slot as usize);
}


#[test]
fn display_broadcast_is_deduplicated_for_clients_with_multiple_surfaces() {
    let mut bridge = ZdsAppSurfaceBridge::new();
    let mut manager = screen();
    let mut server = ZdsServer::new();
    let bounds = Rect::new(10, 10, 40, 30);
    let _first = bridge.create(&mut manager, &mut server, 121, 17, 71, bounds, false).unwrap();
    let _second = bridge.create(&mut manager, &mut server, 121, 17, 71, bounds, false).unwrap();
    assert!(server.sync_display(0, 640, 480, 2560, 32, zds::ZdsPixelFormat::Bgra32, true));

    let mut events = [zds::ZdsEvent::EMPTY; 8];
    let count = bridge.read_events(&mut server, 121, 17, 71, &mut events).unwrap();
    assert_eq!(count, 2);
    assert_eq!(
        events[..count].iter().filter(|event| event.kind == zds::ZdsEventKind::DisplayConnected).count(),
        1,
    );
    assert!(events[..count].iter().all(|event| event.client_id == 121));
}

#[test]
fn focus_sync_fails_closed_when_an_app_surface_loses_its_zdm_generation_lease() {
    let mut bridge = ZdsAppSurfaceBridge::new();
    let mut manager = screen();
    let mut server = ZdsServer::new();
    let grant = bridge.create(
        &mut manager, &mut server, 131, 18, 81, Rect::new(10, 10, 40, 30), true,
    ).unwrap();

    let lease = zdm::ZdmAppSlotLease {
        client_id: grant.client_id,
        process_generation: grant.process_generation,
        slot: grant.wm_slot,
        generation: grant.slot_generation,
    };
    assert!(manager.release_app_slot(lease));
    assert!(!bridge.sync_focus(&mut manager, &server));
}

#[test]
fn focus_sync_ignores_unallocated_hidden_legacy_surfaces() {
    let bridge = ZdsAppSurfaceBridge::new();
    let mut manager = screen();
    let mut server = ZdsServer::new();
    assert!(server.sync_surface(
        1, 1, 0, Rect::new(0, 0, 40, 30), 0, zds::ZdsPixelFormat::Bgra32, false, false,
    ));
    assert!(bridge.sync_focus(&mut manager, &server));
}

#[test]
fn bridge_create_rolls_back_grants_and_slots_when_compositor_sync_fails() {
    let mut bridge = ZdsAppSurfaceBridge::new();
    let mut manager = screen();
    let mut server = ZdsServer::new();
    // A visible legacy WM surface must already have a corresponding ZDM
    // surface before the bridge can commit a new application surface.
    assert!(server.sync_surface(
        1, 1, 0, Rect::new(0, 0, 80, 60), 0,
        zds::ZdsPixelFormat::Bgra32, true, true,
    ));

    assert_eq!(
        bridge.create(
            &mut manager, &mut server, 141, 19, 91,
            Rect::new(10, 10, 40, 30), true,
        ),
        Err(ZdsSurfaceBridgeError::ZdmUnavailable),
    );
    assert_eq!(bridge.active_surfaces(), 0);
    assert_eq!(manager.allocated_app_slots(), 0);
    assert!(server.surface(zdm::ZDM_APP_SURFACE_START).is_none());
}


#[test]
fn destroy_keeps_lease_and_capability_when_zds_unregister_fails() {
    let mut bridge = ZdsAppSurfaceBridge::new();
    let mut manager = screen();
    let mut server = ZdsServer::new();
    let grant = bridge.create(
        &mut manager, &mut server, 151, 20, 111,
        Rect::new(12, 14, 48, 36), true,
    ).unwrap();
    let lease = zdm::ZdmAppSlotLease {
        client_id: grant.client_id,
        process_generation: grant.process_generation,
        slot: grant.wm_slot,
        generation: grant.slot_generation,
    };

    // Simulate an inconsistent logical registry. Destroy must not release the
    // compositor lease or revoke its capability when unregister cannot commit.
    assert!(server.unregister_surface(grant.surface_id));
    assert_eq!(
        bridge.destroy(&mut manager, &mut server, 151, 20, 111, grant.surface_id),
        Err(ZdsSurfaceBridgeError::ZdsUnavailable),
    );
    assert_eq!(bridge.active_surfaces(), 1);
    assert!(manager.owns_app_slot(lease));
    assert!(manager.get(grant.wm_slot as usize).unwrap().visible);
    assert!(bridge.lookup(grant.surface_id).is_some());
}
