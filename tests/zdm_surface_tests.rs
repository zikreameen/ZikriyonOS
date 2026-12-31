#[path = "../core/compositor/mod.rs"]
mod compositor;

mod sys {
    pub const O_RDWR: usize = 2;
    pub const O_RDONLY: usize = 0;
    pub const O_WRONLY: usize = 1;
    pub const O_NONBLOCK: usize = 0x800;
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

    pub unsafe fn munmap(_addr: *mut u8, _len: usize) -> isize {
        0
    }

    pub unsafe fn openat(_path: *const u8, _flags: usize, _mode: usize) -> isize { -1 }
    pub unsafe fn ioctl(_fd: isize, _request: usize, _arg: usize) -> isize { -1 }
    pub unsafe fn close(_fd: isize) -> isize { 0 }
    pub unsafe fn read(_fd: isize, _buf: *mut u8, _len: usize) -> isize { -1 }
    pub unsafe fn write(_fd: isize, _buf: *const u8, _len: usize) -> isize { -1 }
    pub unsafe fn mono_ms() -> u64 { 0 }
    pub unsafe fn sleep_ms(_ms: u64) {}
}

mod shell {
    pub fn read_file(_path: &str, _buf: &mut [u8]) -> isize { -1 }
}

#[path = "../core/fb/mod.rs"]
mod fb;

#[path = "../shell/zdm/mod.rs"]
mod zdm;

use compositor::{DirtyRects, Rect, SHADOW_PAD};

#[test]
fn framebuffer_mode_validation_accepts_supported_formats_and_stride_padding() {
    assert_eq!(fb::validated_fb_stride(800, 600, 16, 0, 800 * 600 * 2), Some(1600));
    assert_eq!(fb::validated_fb_stride(1024, 768, 24, 3200, 3200 * 768), Some(3200));
    assert_eq!(fb::validated_fb_stride(1280, 720, 32, 5200, 5200 * 720), Some(5200));
}

#[test]
fn framebuffer_pixel_layout_validation_matches_supported_formats() {
    assert!(fb::fbdev_layout_supported(16, 11, 5, 0, 5, 6, 0, 0, 5, 0));
    assert!(fb::fbdev_layout_supported(24, 16, 8, 0, 8, 8, 0, 0, 8, 0));
    assert!(fb::fbdev_layout_supported(32, 16, 8, 0, 8, 8, 0, 0, 8, 0));
    assert!(!fb::fbdev_layout_supported(32, 0, 8, 0, 8, 8, 0, 16, 8, 0));
    assert!(!fb::fbdev_layout_supported(32, 16, 8, 1, 8, 8, 0, 0, 8, 0));
    assert!(!fb::fbdev_layout_supported(8, 0, 8, 0, 0, 0, 0, 0, 0, 0));
}

#[test]
fn framebuffer_mode_validation_rejects_unsupported_or_unsafe_modes() {
    assert_eq!(fb::validated_fb_stride(0, 600, 32, 0, 1_000_000), None);
    assert_eq!(fb::validated_fb_stride(800, 0, 32, 0, 1_000_000), None);
    assert_eq!(fb::validated_fb_stride(800, 600, 8, 800, 1_000_000), None);
    assert_eq!(fb::validated_fb_stride(800, 600, 32, 1000, 1_000_000), None);
    assert_eq!(fb::validated_fb_stride(800, 600, 32, 0, 100), None);
    assert_eq!(fb::validated_fb_stride(u32::MAX, 600, 32, 0, usize::MAX), None);
    assert_eq!(fb::validated_fb_stride(800, u32::MAX, 32, u32::MAX, u32::MAX as usize), None);
}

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

static mut TEST_SCANOUT: [u8; 400] = [0; 400];
static mut TEST_BACK: [u8; 400] = [0; 400];

#[test]
fn framebuffer_clip_and_flush_touch_only_the_requested_region() {
    unsafe {
        let scanout = core::ptr::addr_of_mut!(TEST_SCANOUT).cast::<u8>();
        let back = core::ptr::addr_of_mut!(TEST_BACK).cast::<u8>();
        core::ptr::write_bytes(scanout, 0, 400);
        core::ptr::write_bytes(back, 0, 400);
        fb::FB = scanout;
        fb::FB_W = 10;
        fb::FB_H = 10;
        fb::FB_BPP = 32;
        fb::FB_STRIDE = 40;
        fb::FB_LEN = 400;
        fb::fb_target_set(back, 10, 10, 40, 32, 400, 0, 0);
        fb::fb_clip_set(2, 3, 4, 2);
        fb::fb_rect(0, 0, 10, 10, 255, 0, 0);

        let mut y = 0usize;
        while y < 10 {
            let mut x = 0usize;
            while x < 10 {
                let off = (y * 10 + x) * 4;
                let inside = (2..6).contains(&x) && (3..5).contains(&y);
                assert_eq!(*back.add(off + 2) == 255, inside);
                assert_eq!(*back.add(off + 3) == 255, inside);
                x += 1;
            }
            y += 1;
        }

        assert!(fb::fb_flush_rect(2, 3, 4, 2));
        let mut y = 0usize;
        while y < 10 {
            let mut x = 0usize;
            while x < 10 {
                let off = (y * 10 + x) * 4;
                let inside = (2..6).contains(&x) && (3..5).contains(&y);
                if inside {
                    assert_eq!(*scanout.add(off + 2), 255);
                    assert_eq!(*scanout.add(off + 3), 255);
                } else {
                    assert_eq!(*scanout.add(off), 0);
                    assert_eq!(*scanout.add(off + 1), 0);
                    assert_eq!(*scanout.add(off + 2), 0);
                    assert_eq!(*scanout.add(off + 3), 0);
                }
                x += 1;
            }
            y += 1;
        }

        core::ptr::write_bytes(back, 0, 400);
        fb::fb_clip_set(3, 3, 1, 1);
        let source = [0u8, 0, 255, 255, 0, 255, 0, 255,
                      255, 0, 0, 255, 255, 255, 255, 255];
        assert!(fb::fb_blit_surface(source.as_ptr(), 8, 2, 2, 2, 2));
        let expected = (3 * 10 + 3) * 4;
        assert_eq!(*back.add(expected + 2), 255);
        assert_eq!(*back.add(expected + 3), 255);
        assert_eq!(*back.add(expected), 255);

        // Opaque upper surfaces cover lower surfaces; transparent pixels reveal them.
        fb::fb_clip_clear();
        let bottom = [0u8, 0, 255, 255];
        let transparent = [0u8, 0, 0, 0];
        let top = [255u8, 0, 0, 255];
        assert!(fb::fb_blit_surface(bottom.as_ptr(), 4, 1, 1, 4, 4));
        assert!(fb::fb_blit_surface(transparent.as_ptr(), 4, 1, 1, 4, 4));
        let overlap = (4 * 10 + 4) * 4;
        assert_eq!(*back.add(overlap + 2), 255);
        assert_eq!(*back.add(overlap + 3), 255);
        assert!(fb::fb_blit_surface(top.as_ptr(), 4, 1, 1, 4, 4));
        assert_eq!(*back.add(overlap), 255);
        assert_eq!(*back.add(overlap + 2), 0);
        fb::fb_target_reset();
    }
}

#[test]
fn zdm_pixel_span_writes_are_bounded_and_mark_surface_dirty() {
    let mut manager = zdm::ZdmManager::new();
    manager.set_screen_size(200, 200);
    assert_eq!(
        manager.write_pixels(99, 0, &[1]),
        Err(zdm::ZdmPixelWriteError::InvalidSlot)
    );
    assert_eq!(
        manager.write_pixels(0, 0, &[]),
        Err(zdm::ZdmPixelWriteError::EmptyWrite)
    );
    assert_eq!(
        manager.write_pixels(0, 0, &[1]),
        Err(zdm::ZdmPixelWriteError::SurfaceUnavailable)
    );

    let bounds = Rect::new(20, 20, 100, 100);
    assert!(unsafe { manager.sync_surface(0, "IPC probe", bounds, 0, true, true) });
    let length = manager.get(0).unwrap().buffer_len;
    let offset = length - 24;
    manager.finish_legacy_full_redraw();
    manager.mark_rendered(0);
    manager.write_pixels(0, offset, &[0xA1, 0xB2, 0xC3, 0xD4]).unwrap();
    let surface = manager.get(0).unwrap();
    assert!(surface.dirty);
    let copied = unsafe { core::slice::from_raw_parts(surface.buffer.add(offset), 4) };
    assert_eq!(copied, &[0xA1, 0xB2, 0xC3, 0xD4]);
    assert!(manager.damage_len() > 0);
    assert!(manager.clear_surface(0));
    let cleared = manager.get(0).unwrap();
    let cleared_bytes = unsafe {
        core::slice::from_raw_parts(cleared.buffer.add(offset), 4)
    };
    assert_eq!(cleared_bytes, &[0, 0, 0, 0]);
    assert!(cleared.dirty);
    assert_eq!(
        manager.write_pixels(0, length - 1, &[1, 2]),
        Err(zdm::ZdmPixelWriteError::OutOfBounds)
    );
}


#[test]
fn zdm_app_slots_are_disjoint_bounded_and_generation_owned() {
    let mut manager = zdm::ZdmManager::new();
    let mut leases = [zdm::ZdmAppSlotLease::EMPTY; zdm::MAX_ZDM_APP_SURFACES];

    for (index, lease) in leases.iter_mut().enumerate() {
        *lease = manager.allocate_app_slot(100 + index as u32, 7 + index as u32).unwrap();
        assert_eq!(lease.slot as usize, zdm::ZDM_APP_SURFACE_START + index);
        assert!(manager.owns_app_slot(*lease));
        assert!((zdm::ZDM_APP_SURFACE_START..zdm::MAX_ZDM_SURFACES).contains(&(lease.slot as usize)));
    }
    assert_eq!(manager.allocated_app_slots(), zdm::MAX_ZDM_APP_SURFACES);
    assert!(manager.allocate_app_slot(999, 1).is_none());

    let first = leases[0];
    let forged_owner = zdm::ZdmAppSlotLease { client_id: 999, ..first };
    assert!(!manager.release_app_slot(forged_owner));
    assert!(manager.owns_app_slot(first));
    assert!(manager.release_app_slot(first));
    assert!(!manager.owns_app_slot(first));
    assert_eq!(manager.allocated_app_slots(), zdm::MAX_ZDM_APP_SURFACES - 1);

    let replacement = manager.allocate_app_slot(first.client_id, first.process_generation).unwrap();
    assert_eq!(replacement.slot, first.slot);
    assert_ne!(replacement.generation, first.generation);
    assert!(!manager.release_app_slot(first));
    assert!(manager.owns_app_slot(replacement));
}

#[test]
fn zdm_app_slot_allocator_rejects_zero_identity() {
    let mut allocator = zdm::ZdmAppSlotAllocator::new();
    assert!(allocator.allocate(0, 1).is_none());
    assert!(allocator.allocate(1, 0).is_none());
    assert_eq!(allocator.len(), 0);
}


#[test]
fn zdm_app_surface_requires_lease_allocates_buffer_and_tracks_damage() {
    let mut manager = zdm::ZdmManager::new();
    manager.set_screen_size(320, 240);
    manager.finish_legacy_full_redraw();

    let lease = manager.allocate_app_slot(41, 9).unwrap();
    let bounds = Rect::new(24, 32, 120, 80);
    assert!(manager.sync_app_surface(lease, "Zikriyon App", bounds, 7, false, true));
    let surface = manager.get(lease.slot as usize).unwrap();
    assert!(surface.is_allocated());
    assert_eq!(surface.buffer_width, bounds.width);
    assert_eq!(surface.buffer_height, bounds.height);
    assert_eq!(surface.stride, bounds.width * 4);
    assert!(surface.visible);
    assert_eq!(surface.bounds, bounds);
    assert_eq!(surface.origin_x, bounds.x);
    assert_eq!(surface.origin_y, bounds.y);
    assert!(manager.damage_len() > 0);

    manager.finish_legacy_full_redraw();
    manager.write_app_pixels(lease, 0, &[0x10, 0x20, 0x30, 0xFF]).unwrap();
    assert_eq!(
        manager.write_app_pixels(
            zdm::ZdmAppSlotLease { client_id: 99, ..lease },
            0,
            &[1, 2, 3, 4],
        ),
        Err(zdm::ZdmPixelWriteError::SurfaceUnavailable),
    );
    let pixels = manager.get(lease.slot as usize).unwrap();
    assert!(pixels.dirty);
    assert_eq!(unsafe { core::slice::from_raw_parts(pixels.buffer, 4) }, &[0x10, 0x20, 0x30, 0xFF]);

    assert!(!manager.sync_app_surface(
        zdm::ZdmAppSlotLease { client_id: 99, ..lease },
        "forged",
        bounds,
        8,
        false,
        true,
    ));
    assert!(manager.release_app_slot(lease));
    let retired = manager.get(lease.slot as usize).unwrap();
    assert!(!retired.visible);
    assert_eq!(unsafe { core::slice::from_raw_parts(retired.buffer, 4) }, &[0, 0, 0, 0]);
    assert!(manager.damage_len() > 0);
}

#[test]
fn zdm_app_surface_rejects_invalid_geometry_and_stale_lease() {
    let mut manager = zdm::ZdmManager::new();
    manager.set_screen_size(100, 100);
    let lease = manager.allocate_app_slot(5, 2).unwrap();
    assert!(!manager.sync_app_surface(lease, "zero", Rect::new(0, 0, 0, 10), 0, false, true));
    assert!(!manager.sync_app_surface(lease, "oversize", Rect::new(0, 0, 101, 10), 0, false, true));
    assert!(manager.release_app_slot(lease));
    assert!(!manager.sync_app_surface(lease, "stale", Rect::new(1, 1, 10, 10), 0, false, true));
}


#[test]
fn zdm_app_surface_order_respects_z_index_and_stable_ties() {
    let mut manager = zdm::ZdmManager::new();
    manager.set_screen_size(200, 160);
    let first = manager.allocate_app_slot(1, 1).unwrap();
    let second = manager.allocate_app_slot(2, 1).unwrap();
    let third = manager.allocate_app_slot(3, 1).unwrap();
    let bounds = Rect::new(10, 10, 30, 20);

    assert!(manager.sync_app_surface(first, "first", bounds, 20, false, true));
    assert!(manager.sync_app_surface(second, "second", bounds, 5, false, true));
    assert!(manager.sync_app_surface(third, "third", bounds, 20, false, true));

    let mut order = [0usize; zdm::MAX_ZDM_APP_SURFACES];
    let count = manager.app_surface_order(&mut order);
    assert_eq!(count, 3);
    assert_eq!(order[0], second.slot as usize);
    assert_eq!(order[1], first.slot as usize);
    assert_eq!(order[2], third.slot as usize);
}


#[test]
fn zdm_app_surface_rejects_overflowing_and_out_of_screen_origins() {
    let mut manager = zdm::ZdmManager::new();
    manager.set_screen_size(100, 100);
    let lease = manager.allocate_app_slot(71, 3).unwrap();

    assert!(!manager.sync_app_surface(
        lease, "overflow-x", Rect::new(u32::MAX - 4, 2, 10, 10), 7, false, true,
    ));
    assert!(!manager.sync_app_surface(
        lease, "overflow-y", Rect::new(2, u32::MAX - 4, 10, 10), 7, false, true,
    ));
    assert!(!manager.sync_app_surface(
        lease, "outside", Rect::new(101, 2, 10, 10), 7, false, true,
    ));
    assert!(manager.sync_app_surface(
        lease, "partially-clipped", Rect::new(90, 90, 10, 10), 7, false, true,
    ));
}

#[test]
fn dirty_region_coalescing_never_loses_pixels_from_requested_damage() {
    let mut damage = DirtyRects::new();
    let mut expected = [false; 64 * 48];
    let screen_width = 64u32;
    let screen_height = 48u32;

    // Deterministic varied rectangles exercise clipping, overlap, touching and
    // transitive coalescing without relying on timing or random test seeds.
    for index in 0..24u32 {
        let x = (index.wrapping_mul(17).wrapping_add(5)) % 76;
        let y = (index.wrapping_mul(11).wrapping_add(3)) % 58;
        let width = 3 + (index.wrapping_mul(7) % 19);
        let height = 2 + (index.wrapping_mul(13) % 15);
        let rect = Rect::new(x, y, width, height);
        let expanded = rect.with_shadow_pad(SHADOW_PAD).clipped(screen_width, screen_height);
        for py in expanded.y..expanded.y + expanded.height {
            for px in expanded.x..expanded.x + expanded.width {
                expected[(py * screen_width + px) as usize] = true;
            }
        }
        damage.add(rect, screen_width, screen_height);
    }

    if damage.needs_full_redraw() {
        return; // Full-screen fallback safely covers every requested pixel.
    }

    for (index, required) in expected.iter().enumerate() {
        if !required { continue; }
        let x = index as u32 % screen_width;
        let y = index as u32 / screen_width;
        let covered = (0..damage.len()).any(|region_index| {
            let region = damage.get(region_index).unwrap();
            x >= region.x && y >= region.y
                && x < region.x + region.width
                && y < region.y + region.height
        });
        assert!(covered, "damage pixel ({x}, {y}) was dropped");
    }

    for region_index in 0..damage.len() {
        let region = damage.get(region_index).unwrap();
        assert!(region.x + region.width <= screen_width);
        assert!(region.y + region.height <= screen_height);
    }
}

