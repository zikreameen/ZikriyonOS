#[path = "../core/compositor/mod.rs"]
mod compositor;

mod sys {
    static mut TEST_BUFFER: [u8; 65_536] = [0; 65_536];

    pub unsafe fn mmap(
        _addr: usize,
        len: usize,
        _prot: usize,
        _flags: usize,
        _fd: isize,
        _off: usize,
    ) -> isize {
        if len > 65_536 {
            return -12;
        }
        core::ptr::addr_of_mut!(TEST_BUFFER).cast::<u8>() as isize
    }

    pub unsafe fn munmap(_addr: *mut u8, _len: usize) -> isize {
        0
    }
}

#[path = "../shell/zdm/mod.rs"]
mod zdm;

use compositor::{DirtyRects, Rect, SHADOW_PAD};

#[test]
fn rect_clipping_handles_edges_and_saturating_bounds() {
    assert_eq!(
        Rect::new(90, 90, 30, 30).clipped(100, 100),
        Rect::new(90, 90, 10, 10)
    );
    assert_eq!(
        Rect::new(u32::MAX - 2, 4, 20, 5).clipped(100, 100),
        Rect::new(100, 4, 0, 5)
    );
}

#[test]
fn touching_damage_is_coalesced_after_shadow_expansion() {
    let mut damage = DirtyRects::new();
    damage.add(Rect::new(20, 20, 10, 10), 100, 100);
    damage.add(Rect::new(46, 20, 10, 10), 100, 100);
    assert_eq!(damage.len(), 1);
    assert_eq!(damage.get(0), Some(Rect::new(12, 12, 52, 26)));
}

#[test]
fn offscreen_damage_is_ignored_and_queue_overflow_falls_back() {
    let mut damage = DirtyRects::new();
    damage.add(Rect::new(200, 200, 10, 10), 100, 100);
    assert!(damage.is_empty());

    for i in 0..17u32 {
        damage.add(Rect::new(2 + i * 40, 2, 2, 2), 1000, 100);
    }
    assert!(damage.needs_full_redraw());
    assert_eq!(damage.len(), 0);
}

#[test]
fn zdm_allocates_surface_and_tracks_movement_damage() {
    let mut manager = zdm::ZdmManager::new();
    manager.set_screen_size(200, 160);
    manager.finish_legacy_full_redraw();

    let first = Rect::new(10, 12, 24, 18);
    assert!(unsafe { manager.sync_surface(0, "Terminal", first, 0, true, true) });
    let surface = manager.get(0).unwrap();
    assert!(surface.is_allocated());
    assert_eq!(surface.stride, (24 + SHADOW_PAD * 2) * 4);
    assert_eq!(surface.origin_x, 2);
    assert_eq!(surface.origin_y, 4);
    assert_eq!(surface.title, "Terminal");
    assert!(surface.active);
    assert!(surface.dirty);

    manager.finish_legacy_full_redraw();
    let moved = Rect::new(100, 80, 24, 18);
    assert!(unsafe { manager.sync_surface(0, "Terminal", moved, 1, false, true) });
    assert_eq!(manager.damage_len(), 2);
    assert_eq!(manager.damage_at(0), Some(Rect::new(2, 4, 40, 34)));
    assert_eq!(manager.damage_at(1), Some(Rect::new(92, 72, 40, 34)));
    let moved_surface = manager.get(0).unwrap();
    assert_eq!(moved_surface.origin_x, 92);
    assert_eq!(moved_surface.origin_y, 72);
    assert_eq!(moved_surface.z_index, 1);
    assert!(!moved_surface.active);
}

#[test]
fn zdm_rejects_slots_outside_fixed_capacity() {
    let mut manager = zdm::ZdmManager::new();
    manager.set_screen_size(100, 100);
    assert!(!unsafe {
        manager.sync_surface(
            zdm::MAX_ZDM_SURFACES,
            "invalid",
            Rect::new(0, 0, 10, 10),
            0,
            false,
            false,
        )
    });
}

#[test]
fn zdm_records_frame_repaint_metrics() {
    let mut manager = zdm::ZdmManager::new();
    manager.record_frame(3, 640, 2_560, 4, false);
    let stats = manager.frame_stats();
    assert_eq!(stats.regions, 3);
    assert_eq!(stats.repainted_pixels, 640);
    assert_eq!(stats.scanout_bytes, 2_560);
    assert_eq!(stats.elapsed_ms, 4);
    assert!(!stats.full_redraw);
}
