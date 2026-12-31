//! Zikriyon Display Manager (ZDM) surface registry.
//!
//! Owns per-window geometry, stacking, focus/visibility state, bounded damage, and
//! 32-bit BGRA off-screen surface storage. The WM remains the input/event reader and
//! orchestrator; it renders dirty windows into these surfaces, composites them in
//! z-order through clipped damage regions, and flushes those regions to scanout.

pub mod audio;

use crate::compositor::{DirtyRects, Rect, SHADOW_PAD};
use crate::sys::{mmap, munmap};

/// The legacy window manager owns the first seven stable surface slots.
pub const MAX_ZDM_WM_SURFACES: usize = 7;
/// Authenticated ZDS clients receive slots only from this disjoint range.
pub const MAX_ZDM_APP_SURFACES: usize = 7;
pub const ZDM_APP_SURFACE_START: usize = MAX_ZDM_WM_SURFACES;
pub const MAX_ZDM_SURFACES: usize = MAX_ZDM_WM_SURFACES + MAX_ZDM_APP_SURFACES;
pub const SURFACE_BYTES_PER_PIXEL: usize = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ZdmAppSlotLease {
    pub client_id: u32,
    pub process_generation: u32,
    pub slot: u8,
    pub generation: u32,
}

impl ZdmAppSlotLease {
    pub const EMPTY: Self = Self { client_id: 0, process_generation: 0, slot: 0, generation: 0 };
    pub const fn is_valid(self) -> bool {
        self.client_id != 0 && self.process_generation != 0 && self.generation != 0
    }
}

#[derive(Clone, Copy)]
struct ZdmAppSlotRecord {
    client_id: u32,
    process_generation: u32,
    generation: u32,
}

impl ZdmAppSlotRecord {
    const EMPTY: Self = Self { client_id: 0, process_generation: 0, generation: 0 };
    const fn is_valid(self) -> bool {
        self.client_id != 0 && self.process_generation != 0 && self.generation != 0
    }
}

/// Fixed-capacity server-side allocator. Applications never choose compositor slots.
pub struct ZdmAppSlotAllocator {
    records: [ZdmAppSlotRecord; MAX_ZDM_APP_SURFACES],
    next_generation: u32,
}

impl ZdmAppSlotAllocator {
    pub const fn new() -> Self {
        Self { records: [ZdmAppSlotRecord::EMPTY; MAX_ZDM_APP_SURFACES], next_generation: 0 }
    }

    pub const fn len(&self) -> usize {
        let mut count = 0usize;
        let mut index = 0usize;
        while index < MAX_ZDM_APP_SURFACES {
            if self.records[index].is_valid() { count += 1; }
            index += 1;
        }
        count
    }

    pub fn allocate(&mut self, client_id: u32, process_generation: u32) -> Option<ZdmAppSlotLease> {
        if client_id == 0 || process_generation == 0 { return None; }
        let index = self.records.iter().position(|record| !record.is_valid())?;
        let mut generation = self.next_generation;
        let mut attempts = 0usize;
        loop {
            generation = generation.wrapping_add(1);
            if generation == 0 { generation = 1; }
            if !self.records.iter().any(|record| record.is_valid() && record.generation == generation) {
                break;
            }
            attempts += 1;
            if attempts > MAX_ZDM_APP_SURFACES { return None; }
        }
        self.next_generation = generation;
        self.records[index] = ZdmAppSlotRecord { client_id, process_generation, generation };
        Some(ZdmAppSlotLease {
            client_id, process_generation,
            slot: (ZDM_APP_SURFACE_START + index) as u8,
            generation,
        })
    }

    pub fn owns(&self, lease: ZdmAppSlotLease) -> bool {
        if !lease.is_valid() { return false; }
        let slot = lease.slot as usize;
        if !(ZDM_APP_SURFACE_START..MAX_ZDM_SURFACES).contains(&slot) { return false; }
        let record = self.records[slot - ZDM_APP_SURFACE_START];
        record.is_valid()
            && record.client_id == lease.client_id
            && record.process_generation == lease.process_generation
            && record.generation == lease.generation
    }

    pub fn release(&mut self, lease: ZdmAppSlotLease) -> bool {
        if !self.owns(lease) { return false; }
        self.records[lease.slot as usize - ZDM_APP_SURFACE_START] = ZdmAppSlotRecord::EMPTY;
        true
    }
}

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
    app_slots: ZdmAppSlotAllocator,
}

impl ZdmManager {
    pub const fn new() -> Self {
        Self {
            surfaces: [ZdmSurface::EMPTY; MAX_ZDM_SURFACES],
            damage: DirtyRects::new(),
            screen_width: 0,
            screen_height: 0,
            frame_stats: ZdmFrameStats::EMPTY,
            app_slots: ZdmAppSlotAllocator::new(),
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
        let pad = if slot >= ZDM_APP_SURFACE_START { 0 } else { SHADOW_PAD };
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
        let dimensions_match = if slot >= ZDM_APP_SURFACE_START {
            surface.buffer_width == width && surface.buffer_height == height
        } else {
            surface.buffer_width >= width && surface.buffer_height >= height
        };
        if surface.buffer_len >= length && dimensions_match {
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

    /// Allocate one compositor slot from the app-only range (7..14).
    /// The caller must retain this generation-tagged lease for every operation.
    pub fn allocate_app_slot(&mut self, client_id: u32, process_generation: u32) -> Option<ZdmAppSlotLease> {
        self.app_slots.allocate(client_id, process_generation)
    }

    pub fn owns_app_slot(&self, lease: ZdmAppSlotLease) -> bool {
        self.app_slots.owns(lease)
    }

    /// Configure a leased app surface and allocate its ZDM-owned pixel buffer.
    /// Callers must obtain the lease from the authenticated ZDS server control plane.
    pub fn sync_app_surface(
        &mut self,
        lease: ZdmAppSlotLease,
        title: &'static str,
        bounds: Rect,
        z_index: usize,
        active: bool,
        visible: bool,
    ) -> bool {
        if !self.app_slots.owns(lease)
            || self.screen_width == 0
            || self.screen_height == 0
            || bounds.width == 0
            || bounds.height == 0
            || bounds.width > self.screen_width
            || bounds.height > self.screen_height
            || bounds.x >= self.screen_width
            || bounds.y >= self.screen_height
            || bounds.x.checked_add(bounds.width).is_none()
            || bounds.y.checked_add(bounds.height).is_none()
        {
            return false;
        }
        let slot = lease.slot as usize;
        {
            let surface = &mut self.surfaces[slot];
            if surface.visible {
                self.damage.add(surface.bounds, self.screen_width, self.screen_height);
            }
            surface.bounds = bounds;
            surface.z_index = z_index;
            surface.title = title;
            surface.active = active;
            surface.visible = visible;
            surface.dirty = true;
            if visible {
                self.damage.add(bounds, self.screen_width, self.screen_height);
            }
        }
        if visible {
            if !unsafe { self.ensure_buffer(slot) } {
                self.surfaces[slot].visible = false;
                self.damage.full_screen();
                return false;
            }
            let surface = &mut self.surfaces[slot];
            // App buffers are tightly packed to their logical geometry; only
            // legacy WM surfaces carry compositor-owned shadow padding.
            surface.origin_x = surface.bounds.x;
            surface.origin_y = surface.bounds.y;
        }
        true
    }

    /// Retire an app slot only when the exact process-generation lease matches.
    /// Pixels are zeroed and the surface hidden before the slot can be reused.
    pub fn release_app_slot(&mut self, lease: ZdmAppSlotLease) -> bool {
        if !self.app_slots.owns(lease) { return false; }
        let slot = lease.slot as usize;
        if let Some(surface) = self.surfaces.get_mut(slot) {
            if surface.is_allocated() {
                unsafe { core::ptr::write_bytes(surface.buffer, 0, surface.buffer_len); }
                self.damage.add(surface.bounds, self.screen_width, self.screen_height);
            }
            surface.visible = false;
            surface.active = false;
            surface.dirty = true;
        }
        self.app_slots.release(lease)
    }

    pub const fn allocated_app_slots(&self) -> usize {
        self.app_slots.len()
    }

    /// Return visible, allocated app slots in ascending compositor z-order.
    /// Equal z-indices are stable and ordered by slot number.
    pub fn app_surface_order(&self, out: &mut [usize; MAX_ZDM_APP_SURFACES]) -> usize {
        let mut count = 0usize;
        let mut slot = ZDM_APP_SURFACE_START;
        while slot < MAX_ZDM_SURFACES {
            let surface = &self.surfaces[slot];
            if surface.visible && surface.is_allocated() {
                let mut insert_at = count;
                while insert_at > 0 {
                    let previous_slot = out[insert_at - 1];
                    let previous = &self.surfaces[previous_slot];
                    if previous.z_index < surface.z_index
                        || (previous.z_index == surface.z_index && previous_slot < slot)
                    {
                        break;
                    }
                    out[insert_at] = previous_slot;
                    insert_at -= 1;
                }
                out[insert_at] = slot;
                count += 1;
            }
            slot += 1;
        }
        count
    }

    /// Raise an authenticated app surface within the app compositor layer.
    /// Existing app order is normalized first, preventing z-index overflow.
    /// Return every visible surface in ascending global compositor z-order.
    /// Unallocated legacy WM surfaces are included so the WM can draw its fallback.
    pub fn compositor_order(&self, out: &mut [usize; MAX_ZDM_SURFACES]) -> usize {
        let mut count = 0usize;
        let mut slot = 0usize;
        while slot < MAX_ZDM_SURFACES {
            let surface = &self.surfaces[slot];
            if surface.visible {
                let mut insert_at = count;
                while insert_at > 0 {
                    let previous_slot = out[insert_at - 1];
                    let previous = &self.surfaces[previous_slot];
                    if previous.z_index < surface.z_index
                        || (previous.z_index == surface.z_index && previous_slot < slot)
                    {
                        break;
                    }
                    out[insert_at] = previous_slot;
                    insert_at -= 1;
                }
                out[insert_at] = slot;
                count += 1;
            }
            slot += 1;
        }
        count
    }

    /// Raise any visible WM or app surface to the top of the global stack.
    /// Existing order is normalized first to avoid z-index overflow.
    pub fn raise_surface(&mut self, target: usize) -> bool {
        if target >= MAX_ZDM_SURFACES || !self.surfaces[target].visible {
            return false;
        }
        let mut order = [0usize; MAX_ZDM_SURFACES];
        let count = self.compositor_order(&mut order);
        let mut index = 0usize;
        while index < count {
            let slot = order[index];
            self.surfaces[slot].z_index = index;
            self.surfaces[slot].dirty = true;
            self.damage.add(self.surfaces[slot].bounds, self.screen_width, self.screen_height);
            index += 1;
        }
        self.surfaces[target].z_index = count;
        self.surfaces[target].dirty = true;
        self.damage.add(self.surfaces[target].bounds, self.screen_width, self.screen_height);
        true
    }

    pub fn set_surface_z_index(&mut self, slot: usize, z_index: usize) -> bool {
        let Some(surface) = self.surfaces.get_mut(slot) else { return false; };
        if !surface.visible { return false; }
        if surface.z_index != z_index {
            surface.z_index = z_index;
            surface.dirty = true;
            self.damage.add(surface.bounds, self.screen_width, self.screen_height);
        }
        true
    }

    pub fn raise_app_surface(&mut self, lease: ZdmAppSlotLease) -> bool {
        self.app_slots.owns(lease) && self.raise_surface(lease.slot as usize)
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

    /// Write pixels only through the exact app-slot lease issued to an
    /// authenticated process generation. App IPC must use this API rather than
    /// supplying a compositor slot directly.
    pub fn write_app_pixels(
        &mut self,
        lease: ZdmAppSlotLease,
        offset: usize,
        pixels: &[u8],
    ) -> Result<(), ZdmPixelWriteError> {
        if !self.app_slots.owns(lease) {
            return Err(ZdmPixelWriteError::SurfaceUnavailable);
        }
        self.write_pixels(lease.slot as usize, offset, pixels)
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
