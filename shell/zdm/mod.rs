//! Zikriyon Display Manager (ZDM) surface registry.
//!
//! Owns per-window geometry, stacking, focus/visibility state, bounded damage, and
//! 32-bit BGRA off-screen surface storage. The WM remains the input/event reader and
//! orchestrator; it renders dirty windows into these surfaces, composites them in
//! z-order through clipped damage regions, and flushes those regions to scanout.

use crate::compositor::{DirtyRects, Rect, SHADOW_PAD};
use crate::sys::{mmap, munmap};

pub const MAX_ZDM_SURFACES: usize = 7;
pub const SURFACE_BYTES_PER_PIXEL: usize = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ZdmPixelWriteError {
    InvalidSlot,
    SurfaceUnavailable,
    EmptyWrite,
    OutOfBounds,
}
const MAP_PRIVATE_ANONYMOUS: usize = 0x22;
const PROT_READ_WRITE: usize = 0x3;

#[derive(Clone, Copy)]
pub struct ZdmSurface {
    pub buffer: *mut u8,
    pub buffer_len: usize,
    pub stride: u32,
    pub buffer_width: u32,
    pub buffer_height: u32,
    pub origin_x: u32,
    pub origin_y: u32,
    pub bounds: Rect,
    pub z_index: usize,
    pub title: &'static str,
    pub dirty: bool,
    pub active: bool,
    pub visible: bool,
}

impl ZdmSurface {
    pub const EMPTY: Self = Self {
        buffer: core::ptr::null_mut(),
        buffer_len: 0,
        stride: 0,
        buffer_width: 0,
        buffer_height: 0,
        origin_x: 0,
        origin_y: 0,
        bounds: Rect::EMPTY,
        z_index: 0,
        title: "",
        dirty: false,
        active: false,
        visible: false,
    };

    pub const fn is_allocated(&self) -> bool {
        !self.buffer.is_null() && self.buffer_len != 0
    }
}

#[derive(Clone, Copy)]
pub struct ZdmFrameStats {
    pub regions: u32,
    pub repainted_pixels: u64,
    pub scanout_bytes: u64,
    pub elapsed_ms: u64,
    pub full_redraw: bool,
}

impl ZdmFrameStats {
    pub const EMPTY: Self = Self {
        regions: 0,
        repainted_pixels: 0,
        scanout_bytes: 0,
        elapsed_ms: 0,
        full_redraw: false,
    };
}

/// Fixed-capacity manager. No heap allocator or std runtime is required.
pub struct ZdmManager {
    surfaces: [ZdmSurface; MAX_ZDM_SURFACES],
    damage: DirtyRects,
    screen_width: u32,
    screen_height: u32,
    frame_stats: ZdmFrameStats,
}

impl ZdmManager {
    pub const fn new() -> Self {
        Self {
            surfaces: [ZdmSurface::EMPTY; MAX_ZDM_SURFACES],
            damage: DirtyRects::new(),
            screen_width: 0,
            screen_height: 0,
            frame_stats: ZdmFrameStats::EMPTY,
        }
    }

    pub fn set_screen_size(&mut self, width: u32, height: u32) {
        if self.screen_width != width || self.screen_height != height {
            self.screen_width = width;
            self.screen_height = height;
            self.damage.full_screen();
            for surface in self.surfaces.iter_mut() {
                if surface.visible {
                    surface.dirty = true;
                }
            }
        }
    }

    /// Register or refresh one stable WM slot and ensure its off-screen storage exists.
    pub unsafe fn sync_surface(
        &mut self,
        slot: usize,
        title: &'static str,
        bounds: Rect,
        z_index: usize,
        active: bool,
        visible: bool,
    ) -> bool {
        if slot >= MAX_ZDM_SURFACES {
            return false;
        }

        {
            let surface = &mut self.surfaces[slot];
            let changed = surface.bounds != bounds
                || surface.z_index != z_index
                || surface.active != active
                || surface.visible != visible
                || surface.title != title;

            if changed {
                if surface.visible {
                    self.damage.add(surface.bounds, self.screen_width, self.screen_height);
                }
                if visible {
                    self.damage.add(bounds, self.screen_width, self.screen_height);
                }
                surface.bounds = bounds;
                surface.z_index = z_index;
                surface.active = active;
                surface.visible = visible;
                surface.title = title;
                surface.dirty = true;
            }
        }

        if visible {
            if !self.ensure_buffer(slot) {
                let surface = &mut self.surfaces[slot];
                if !surface.buffer.is_null() && surface.buffer_len != 0 {
                    let _ = munmap(surface.buffer, surface.buffer_len);
                }
                surface.buffer = core::ptr::null_mut();
                surface.buffer_len = 0;
                surface.stride = 0;
                surface.buffer_width = 0;
                surface.buffer_height = 0;
                surface.dirty = true;
                self.damage.full_screen();
                return false;
            }
            let surface = &mut self.surfaces[slot];
            surface.origin_x = surface.bounds.x.saturating_sub(SHADOW_PAD);
            surface.origin_y = surface.bounds.y.saturating_sub(SHADOW_PAD);
        }
        true
    }

    unsafe fn ensure_buffer(&mut self, slot: usize) -> bool {
        let surface = &mut self.surfaces[slot];
        let pad = SHADOW_PAD;
        let width = surface.bounds.width.saturating_add(pad.saturating_mul(2));
        let height = surface.bounds.height.saturating_add(pad.saturating_mul(2));
        let Some(stride) = (width as usize).checked_mul(SURFACE_BYTES_PER_PIXEL) else {
            return false;
        };
        let Some(length) = stride.checked_mul(height as usize) else {
            return false;
        };
        if length == 0 {
            return false;
        }
        if surface.buffer_len >= length
            && surface.buffer_width >= width
            && surface.buffer_height >= height
        {
            return true;
        }

        let mapped = mmap(0, length, PROT_READ_WRITE, MAP_PRIVATE_ANONYMOUS, -1, 0);
        if mapped < 0 {
            return false;
        }
        let next = mapped as *mut u8;
        core::ptr::write_bytes(next, 0, length);
        if !surface.buffer.is_null() && surface.buffer_len != 0 {
            let _ = munmap(surface.buffer, surface.buffer_len);
        }
        surface.buffer = next;
        surface.buffer_len = length;
        surface.stride = stride as u32;
        surface.buffer_width = width;
        surface.buffer_height = height;
        surface.origin_x = surface.bounds.x.saturating_sub(pad);
        surface.origin_y = surface.bounds.y.saturating_sub(pad);
        surface.dirty = true;
        true
    }

    pub fn get(&self, slot: usize) -> Option<&ZdmSurface> {
        self.surfaces.get(slot)
    }

    pub fn record_frame(
        &mut self,
        regions: u32,
        repainted_pixels: u64,
        scanout_bytes: u64,
        elapsed_ms: u64,
        full_redraw: bool,
    ) {
        self.frame_stats = ZdmFrameStats {
            regions,
            repainted_pixels,
            scanout_bytes,
            elapsed_ms,
            full_redraw,
        };
    }

    pub const fn frame_stats(&self) -> ZdmFrameStats {
        self.frame_stats
    }

    /// Copy a bounded pixel span into ZDM-owned storage. IPC callers pass bytes,
    /// never a pointer into another process. The write marks the owning window dirty.
    pub fn write_pixels(
        &mut self,
        slot: usize,
        offset: usize,
        pixels: &[u8],
    ) -> Result<(), ZdmPixelWriteError> {
        if slot >= MAX_ZDM_SURFACES {
            return Err(ZdmPixelWriteError::InvalidSlot);
        }
        if pixels.is_empty() {
            return Err(ZdmPixelWriteError::EmptyWrite);
        }
        let surface = &mut self.surfaces[slot];
        if !surface.is_allocated() || !surface.visible {
            return Err(ZdmPixelWriteError::SurfaceUnavailable);
        }
        let Some(end) = offset.checked_add(pixels.len()) else {
            return Err(ZdmPixelWriteError::OutOfBounds);
        };
        if end > surface.buffer_len {
            return Err(ZdmPixelWriteError::OutOfBounds);
        }
        unsafe {
            core::ptr::copy_nonoverlapping(
                pixels.as_ptr(),
                surface.buffer.add(offset),
                pixels.len(),
            );
        }
        surface.dirty = true;
        self.damage.add(surface.bounds, self.screen_width, self.screen_height);
        Ok(())
    }

    /// Zero a retired client's ZDM buffer before its fixed slot can be reused.
    /// This prevents pixels from a previous process generation leaking into a
    /// newly granted surface even when the backing mapping is retained.
    pub fn clear_surface(&mut self, slot: usize) -> bool {
        let Some(surface) = self.surfaces.get_mut(slot) else {
            return false;
        };
        if !surface.is_allocated() {
            return false;
        }
        unsafe {
            core::ptr::write_bytes(surface.buffer, 0, surface.buffer_len);
        }
        surface.dirty = true;
        self.damage.add(surface.bounds, self.screen_width, self.screen_height);
        true
    }

    pub fn mark_dirty(&mut self, slot: usize) {
        if let Some(surface) = self.surfaces.get_mut(slot) {
            if surface.visible {
                surface.dirty = true;
                self.damage.add(surface.bounds, self.screen_width, self.screen_height);
            }
        }
    }

    pub fn mark_rendered(&mut self, slot: usize) {
        if let Some(surface) = self.surfaces.get_mut(slot) {
            surface.dirty = false;
        }
    }

    pub fn damage(&mut self, rect: Rect) {
        self.damage.add(rect, self.screen_width, self.screen_height);
    }

    pub fn damage_full_screen(&mut self) {
        self.damage.full_screen();
    }

    pub const fn damage_len(&self) -> usize {
        self.damage.len()
    }

    pub const fn needs_full_redraw(&self) -> bool {
        self.damage.needs_full_redraw()
    }

    pub fn damage_at(&self, index: usize) -> Option<Rect> {
        self.damage.get(index)
    }

    /// Called only after the legacy WM has completed its safe full-frame redraw.
    /// Surface dirty flags remain set until the surface renderer consumes them.
    pub fn finish_legacy_full_redraw(&mut self) {
        self.damage.clear();
    }
}

pub static mut ZDM: ZdmManager = ZdmManager::new();
