//! Zikriyon Display Server (ZDS).
//! ZDS coordinates display topology, logical client/surface registration, focus,
//! and delivery of display/input events. It does not own pixel buffers or paint
//! pixels; those responsibilities stay with ZDM and the compositor backend.

pub mod bridge;
pub mod capability;
pub mod protocol;
#[cfg(not(test))]
pub mod ipc;
#[cfg(not(test))]
pub mod input_ipc;

use crate::compositor::Rect;

pub const MAX_ZDS_DISPLAYS: usize = 2;
/// Seven slots remain reserved for legacy WM surfaces; the remaining seven
/// are the ZDS application surface range mirrored by ZDM.
pub const MAX_ZDS_WM_SURFACES: usize = 7;
pub const MAX_ZDS_SURFACES: usize = 14;
pub const MAX_ZDS_EVENTS: usize = 32;
pub const MAX_ZDS_EVENTS_PER_CLIENT: usize = 8;
pub const MAX_ZDS_INPUT_DEVICES: usize = 3;

#[derive(Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum ZdsPixelFormat {
    Bgra32 = 0,
    Bgr24 = 1,
    Rgb565 = 2,
}

impl ZdsPixelFormat {
    pub const fn bits_per_pixel(self) -> u32 {
        match self {
            Self::Bgra32 => 32,
            Self::Bgr24 => 24,
            Self::Rgb565 => 16,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum ZdsInputDeviceKind {
    Keyboard = 0,
    Pointer = 1,
    Touch = 2,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct ZdsInputDevice {
    pub id: u8,
    pub kind: ZdsInputDeviceKind,
    pub connected: bool,
    pub generation: u32,
}

impl ZdsInputDevice {
    pub const EMPTY: Self = Self {
        id: 0,
        kind: ZdsInputDeviceKind::Keyboard,
        connected: false,
        generation: 0,
    };
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct ZdsDisplay {
    pub id: u8,
    pub width: u32,
    pub height: u32,
    pub stride: u32,
    pub bits_per_pixel: u32,
    pub format: ZdsPixelFormat,
    pub connected: bool,
    pub primary: bool,
    pub generation: u32,
}

impl ZdsDisplay {
    pub const EMPTY: Self = Self {
        id: 0,
        width: 0,
        height: 0,
        stride: 0,
        bits_per_pixel: 0,
        format: ZdsPixelFormat::Bgra32,
        connected: false,
        primary: false,
        generation: 0,
    };
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct ZdsSurface {
    pub client_id: u32,
    pub surface_id: u32,
    pub wm_slot: u8,
    pub bounds: Rect,
    pub z_index: u8,
    pub format: ZdsPixelFormat,
    pub visible: bool,
    pub active: bool,
    pub generation: u32,
}

impl ZdsSurface {
    pub const EMPTY: Self = Self {
        client_id: 0,
        surface_id: 0,
        wm_slot: 0,
        bounds: Rect::EMPTY,
        z_index: 0,
        format: ZdsPixelFormat::Bgra32,
        visible: false,
        active: false,
        generation: 0,
    };

    pub const fn is_valid(&self) -> bool {
        self.surface_id != 0 && self.client_id != 0
    }

    pub fn contains(&self, x: u32, y: u32) -> bool {
        self.visible
            && x >= self.bounds.x
            && y >= self.bounds.y
            && x < self.bounds.x.saturating_add(self.bounds.width)
            && y < self.bounds.y.saturating_add(self.bounds.height)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum ZdsEventKind {
    DisplayConnected = 0,
    DisplayDisconnected = 1,
    DisplayChanged = 2,
    SurfaceRegistered = 3,
    SurfaceUnregistered = 4,
    SurfaceChanged = 5,
    FocusChanged = 6,
    Key = 7,
    PointerMove = 8,
    PointerButton = 9,
    InputDeviceConnected = 10,
    InputDeviceDisconnected = 11,
}

#[derive(Clone, Copy)]
pub struct ZdsEvent {
    pub kind: ZdsEventKind,
    pub client_id: u32,
    pub surface_id: u32,
    pub display_id: u8,
    pub code: u16,
    pub value: i32,
    pub x: i32,
    pub y: i32,
    pub sequence: u32,
}

impl ZdsEvent {
    pub const EMPTY: Self = Self {
        kind: ZdsEventKind::DisplayChanged,
        client_id: 0,
        surface_id: 0,
        display_id: 0,
        code: 0,
        value: 0,
        x: 0,
        y: 0,
        sequence: 0,
    };
}

pub struct ZdsEventQueue {
    entries: [ZdsEvent; MAX_ZDS_EVENTS],
    head: usize,
    len: usize,
    dropped: u32,
    coalesced: u32,
}

impl ZdsEventQueue {
    pub const fn new() -> Self {
        Self {
            entries: [ZdsEvent::EMPTY; MAX_ZDS_EVENTS],
            head: 0,
            len: 0,
            dropped: 0,
            coalesced: 0,
        }
    }

    pub fn push(&mut self, event: ZdsEvent) -> bool {
        // Pointer motion is state-like rather than a lossless transition stream:
        // keep only the newest pending position for the same logical surface.
        if event.kind == ZdsEventKind::PointerMove {
            let mut offset = 0usize;
            while offset < self.len {
                let index = (self.head + self.len - 1 - offset) % MAX_ZDS_EVENTS;
                let pending = self.entries[index];
                if pending.client_id == event.client_id {
                    // Coalesce only within the client's trailing motion run.
                    // Never move a later pointer position ahead of a button,
                    // key, lifecycle, or another-surface event.
                    if pending.kind == ZdsEventKind::PointerMove
                        && pending.surface_id == event.surface_id
                    {
                        self.entries[index] = event;
                        self.coalesced = self.coalesced.saturating_add(1);
                        return true;
                    }
                    break;
                }
                offset += 1;
            }
        }

        // Bound one client's share of the global queue so a noisy app
        // cannot consume every event slot before other clients are serviced.
        let mut client_count = 0usize;
        let mut client_motion_offset = None;
        let mut offset = 0usize;
        while offset < self.len {
            let index = (self.head + offset) % MAX_ZDS_EVENTS;
            let pending = self.entries[index];
            if pending.client_id == event.client_id {
                client_count += 1;
                if client_motion_offset.is_none() && pending.kind == ZdsEventKind::PointerMove {
                    client_motion_offset = Some(offset);
                }
            }
            offset += 1;
        }
        if client_count >= MAX_ZDS_EVENTS_PER_CLIENT {
            if event.kind != ZdsEventKind::PointerMove {
                if let Some(remove_offset) = client_motion_offset {
                    let mut shift = remove_offset;
                    while shift + 1 < self.len {
                        let dst = (self.head + shift) % MAX_ZDS_EVENTS;
                        let src = (self.head + shift + 1) % MAX_ZDS_EVENTS;
                        self.entries[dst] = self.entries[src];
                        shift += 1;
                    }
                    self.len -= 1;
                } else {
                    self.dropped = self.dropped.saturating_add(1);
                    return false;
                }
            } else {
                self.dropped = self.dropped.saturating_add(1);
                return false;
            }
        }

        if self.len == MAX_ZDS_EVENTS {
            // Preserve key/button/lifecycle events by evicting the oldest stale
            // pointer-motion sample first. If no motion sample exists, reject
            // the incoming event and account for the overflow.
            if event.kind == ZdsEventKind::PointerMove {
                self.dropped = self.dropped.saturating_add(1);
                return false;
            }
            let mut motion_offset = 0usize;
            while motion_offset < self.len {
                let index = (self.head + motion_offset) % MAX_ZDS_EVENTS;
                if self.entries[index].kind == ZdsEventKind::PointerMove {
                    let mut shift = motion_offset;
                    while shift + 1 < self.len {
                        let dst = (self.head + shift) % MAX_ZDS_EVENTS;
                        let src = (self.head + shift + 1) % MAX_ZDS_EVENTS;
                        self.entries[dst] = self.entries[src];
                        shift += 1;
                    }
                    self.len -= 1;
                    break;
                }
                motion_offset += 1;
            }
            if self.len == MAX_ZDS_EVENTS {
                self.dropped = self.dropped.saturating_add(1);
                return false;
            }
        }
        let tail = (self.head + self.len) % MAX_ZDS_EVENTS;
        self.entries[tail] = event;
        self.len += 1;
        true
    }

    pub fn pop(&mut self) -> Option<ZdsEvent> {
        if self.len == 0 {
            return None;
        }
        let event = self.entries[self.head];
        self.head = (self.head + 1) % MAX_ZDS_EVENTS;
        self.len -= 1;
        Some(event)
    }

    pub const fn len(&self) -> usize {
        self.len
    }

    pub const fn dropped(&self) -> u32 {
        self.dropped
    }

    pub const fn coalesced(&self) -> u32 {
        self.coalesced
    }
}

pub struct ZdsServer {
    displays: [ZdsDisplay; MAX_ZDS_DISPLAYS],
    input_devices: [ZdsInputDevice; MAX_ZDS_INPUT_DEVICES],
    surfaces: [ZdsSurface; MAX_ZDS_SURFACES],
    events: ZdsEventQueue,
    focused_surface: u32,
    pointer_capture_surface: u32,
    pointer_capture_button: u16,
    generation: u32,
    sequence: u32,
}

impl ZdsServer {
    pub const fn new() -> Self {
        Self {
            displays: [ZdsDisplay::EMPTY; MAX_ZDS_DISPLAYS],
            input_devices: [ZdsInputDevice::EMPTY; MAX_ZDS_INPUT_DEVICES],
            surfaces: [ZdsSurface::EMPTY; MAX_ZDS_SURFACES],
            events: ZdsEventQueue::new(),
            focused_surface: 0,
            pointer_capture_surface: 0,
            pointer_capture_button: 0,
            generation: 1,
            sequence: 0,
        }
    }

    fn next_generation(&mut self) -> u32 {
        self.generation = self.generation.wrapping_add(1).max(1);
        self.generation
    }

    fn broadcast_to_app_clients(
        &mut self,
        kind: ZdsEventKind,
        surface_id: u32,
        display_id: u8,
        code: u16,
        value: i32,
        x: i32,
        y: i32,
    ) -> bool {
        let mut recipients = [0u32; MAX_ZDS_SURFACES];
        let mut recipient_count = 0usize;
        for surface in self.surfaces.iter() {
            if surface.is_valid() && surface.wm_slot as usize >= MAX_ZDS_WM_SURFACES {
                let mut seen = false;
                let mut index = 0usize;
                while index < recipient_count {
                    if recipients[index] == surface.client_id {
                        seen = true;
                        break;
                    }
                    index += 1;
                }
                if !seen {
                    recipients[recipient_count] = surface.client_id;
                    recipient_count += 1;
                }
            }
        }
        let mut delivered = true;
        let mut index = 0usize;
        while index < recipient_count {
            delivered &= self.emit(
                kind,
                recipients[index],
                surface_id,
                display_id,
                code,
                value,
                x,
                y,
            );
            index += 1;
        }
        delivered
    }

    fn emit(
        &mut self,
        kind: ZdsEventKind,
        client_id: u32,
        surface_id: u32,
        display_id: u8,
        code: u16,
        value: i32,
        x: i32,
        y: i32,
    ) -> bool {
        self.sequence = self.sequence.wrapping_add(1);
        self.events.push(ZdsEvent {
            kind,
            client_id,
            surface_id,
            display_id,
            code,
            value,
            x,
            y,
            sequence: self.sequence,
        })
    }

    pub fn sync_display(
        &mut self,
        id: u8,
        width: u32,
        height: u32,
        stride: u32,
        bits_per_pixel: u32,
        format: ZdsPixelFormat,
        primary: bool,
    ) -> bool {
        let Some(minimum_stride) = width.checked_mul(bits_per_pixel / 8) else {
            return false;
        };
        if id as usize >= MAX_ZDS_DISPLAYS
            || width == 0
            || height == 0
            || bits_per_pixel != format.bits_per_pixel()
            || stride < minimum_stride
        {
            return false;
        }
        let slot = id as usize;
        let previous = self.displays[slot];
        // A connected topology must always have one primary output. Preserve
        // the current primary on ordinary metadata updates; otherwise promote
        // the first connected output unless the caller explicitly selects one.
        let has_other_primary = self.displays.iter().enumerate().any(|(index, display)| {
            index != slot && display.connected && display.primary
        });
        let effective_primary = primary
            || (previous.connected && previous.primary)
            || !has_other_primary;
        let changed = !previous.connected
            || previous.width != width
            || previous.height != height
            || previous.stride != stride
            || previous.bits_per_pixel != bits_per_pixel
            || previous.format != format
            || previous.primary != effective_primary;
        if !changed {
            return true;
        }

        let mut demoted_primary = None;
        if effective_primary {
            for display in self.displays.iter_mut() {
                if display.connected && display.primary && display.id != id {
                    demoted_primary = Some(*display);
                    display.primary = false;
                }
            }
        }
        let generation = self.next_generation();
        self.displays[slot] = ZdsDisplay {
            id,
            width,
            height,
            stride,
            bits_per_pixel,
            format,
            connected: true,
            primary: effective_primary,
            generation,
        };
        let kind = if previous.connected {
            ZdsEventKind::DisplayChanged
        } else {
            ZdsEventKind::DisplayConnected
        };
        let mut delivered = true;
        if let Some(demoted) = demoted_primary {
            delivered &= self.broadcast_to_app_clients(
                ZdsEventKind::DisplayChanged, 0, demoted.id, 0, 0,
                demoted.width as i32, demoted.height as i32,
            );
        }
        delivered &= self.broadcast_to_app_clients(
            kind, 0, id, 0, effective_primary as i32, width as i32, height as i32,
        );
        delivered
    }

    pub fn sync_input_device(
        &mut self,
        id: u8,
        kind: ZdsInputDeviceKind,
        connected: bool,
    ) -> bool {
        if id as usize >= MAX_ZDS_INPUT_DEVICES {
            return false;
        }
        let slot = id as usize;
        let previous = self.input_devices[slot];
        if previous.connected && previous.kind != kind {
            return false;
        }
        if previous.connected == connected && (!connected || previous.kind == kind) {
            return true;
        }
        let generation = self.next_generation();
        self.input_devices[slot] = ZdsInputDevice {
            id,
            kind,
            connected,
            generation,
        };
        if !connected
            && (kind == ZdsInputDeviceKind::Pointer || kind == ZdsInputDeviceKind::Touch)
        {
            // A disconnected pointing device must not leave a client holding
            // pointer capture indefinitely.
            self.pointer_capture_surface = 0;
            self.pointer_capture_button = 0;
        }
        let event_kind = if connected {
            ZdsEventKind::InputDeviceConnected
        } else {
            ZdsEventKind::InputDeviceDisconnected
        };
        self.broadcast_to_app_clients(event_kind, 0, 0, id as u16, kind as i32, 0, 0)
    }

    pub fn input_device(&self, id: usize) -> Option<&ZdsInputDevice> {
        self.input_devices.get(id).filter(|device| device.connected)
    }

    /// Route input only when it comes from the currently registered device
    /// generation. A stale reader cannot inject events after hot-unplug/replug.
    pub fn route_key_from_device(
        &mut self, id: u8, generation: u32, code: u16, pressed: bool,
    ) -> bool {
        let valid = self.input_devices.get(id as usize).map(|device| {
            device.connected
                && device.kind == ZdsInputDeviceKind::Keyboard
                && device.generation == generation
        }).unwrap_or(false);
        valid && self.route_key(code, pressed)
    }

    pub fn route_pointer_from_device(
        &mut self, id: u8, generation: u32, x: u32, y: u32, button: u16, pressed: bool,
    ) -> bool {
        let valid = self.input_devices.get(id as usize).map(|device| {
            device.connected
                && (device.kind == ZdsInputDeviceKind::Pointer
                    || device.kind == ZdsInputDeviceKind::Touch)
                && device.generation == generation
        }).unwrap_or(false);
        valid && self.route_pointer(x, y, button, pressed)
    }

    /// Send current display and input-device state to a newly authenticated
    /// app client after its first surface capability is granted.
    pub fn emit_initial_state_to_client(&mut self, client_id: u32) -> usize {
        if client_id == 0 {
            return 0;
        }
        let mut delivered = 0usize;
        let mut display_index = 0usize;
        while display_index < MAX_ZDS_DISPLAYS {
            let display = self.displays[display_index];
            if display.connected
                && self.emit(
                    ZdsEventKind::DisplayConnected,
                    client_id,
                    0,
                    display.id,
                    0,
                    display.primary as i32,
                    display.width as i32,
                    display.height as i32,
                )
            {
                delivered += 1;
            }
            display_index += 1;
        }
        let mut device_index = 0usize;
        while device_index < MAX_ZDS_INPUT_DEVICES {
            let device = self.input_devices[device_index];
            if device.connected
                && self.emit(
                    ZdsEventKind::InputDeviceConnected,
                    client_id,
                    0,
                    0,
                    device.id as u16,
                    device.kind as i32,
                    0,
                    0,
                )
            {
                delivered += 1;
            }
            device_index += 1;
        }
        delivered
    }

    /// Select a connected output as primary and notify clients about the
    /// topology migration. Exactly one connected display remains primary.
    pub fn set_primary_display(&mut self, id: u8) -> bool {
        if id as usize >= MAX_ZDS_DISPLAYS || !self.displays[id as usize].connected {
            return false;
        }
        if self.displays[id as usize].primary {
            return true;
        }

        let mut previous_primary = None;
        for display in self.displays.iter_mut() {
            if display.connected && display.primary {
                previous_primary = Some(*display);
                display.primary = false;
            }
        }
        self.displays[id as usize].primary = true;
        let selected = self.displays[id as usize];
        let mut delivered = true;
        if let Some(previous) = previous_primary {
            delivered &= self.broadcast_to_app_clients(
                ZdsEventKind::DisplayChanged, 0, previous.id, 0, 0,
                previous.width as i32, previous.height as i32,
            );
        }
        delivered &= self.broadcast_to_app_clients(
            ZdsEventKind::DisplayChanged, 0, selected.id, 0, 1,
            selected.width as i32, selected.height as i32,
        );
        delivered
    }

    pub fn disconnect_display(&mut self, id: u8) -> bool {
        if id as usize >= MAX_ZDS_DISPLAYS || !self.displays[id as usize].connected {
            return false;
        }
        let was_primary = self.displays[id as usize].primary;
        self.displays[id as usize] = ZdsDisplay::EMPTY;
        let mut delivered =
            self.broadcast_to_app_clients(ZdsEventKind::DisplayDisconnected, 0, id, 0, 0, 0, 0);

        // If the primary output disappears, promote the lowest-ID connected
        // output so clients never observe a connected topology with no primary.
        if was_primary {
            let fallback = self.displays.iter().position(|display| display.connected);
            if let Some(index) = fallback {
                self.displays[index].primary = true;
                let display = self.displays[index];
                delivered &= self.broadcast_to_app_clients(
                    ZdsEventKind::DisplayChanged,
                    0,
                    display.id,
                    0,
                    1,
                    display.width as i32,
                    display.height as i32,
                );
            }
        }
        delivered
    }

    pub fn sync_surface(
        &mut self,
        client_id: u32,
        surface_id: u32,
        wm_slot: usize,
        bounds: Rect,
        z_index: usize,
        format: ZdsPixelFormat,
        visible: bool,
        active: bool,
    ) -> bool {
        if client_id == 0
            || surface_id == 0
            || wm_slot >= MAX_ZDS_SURFACES
            || (visible && bounds.is_empty())
            || bounds.x.checked_add(bounds.width).is_none()
            || bounds.y.checked_add(bounds.height).is_none()
        {
            return false;
        }

        let slot = wm_slot;
        let previous = self.surfaces[slot];
        if previous.is_valid()
            && (previous.surface_id != surface_id || previous.client_id != client_id)
        {
            return false;
        }
        if z_index >= MAX_ZDS_SURFACES {
            return false;
        }
        for (index, surface) in self.surfaces.iter().enumerate() {
            if index != slot && surface.is_valid() && surface.surface_id == surface_id {
                return false;
            }
        }

        let changed = !previous.is_valid()
            || previous.client_id != client_id
            || previous.bounds != bounds
            || previous.z_index != z_index as u8
            || previous.format != format
            || previous.visible != visible
            || previous.active != active;
        if !changed {
            return true;
        }

        let generation = self.next_generation();
        self.surfaces[slot] = ZdsSurface {
            client_id,
            surface_id,
            wm_slot: slot as u8,
            bounds,
            z_index: z_index.min(u8::MAX as usize) as u8,
            format,
            visible,
            active,
            generation,
        };
        if !visible && self.pointer_capture_surface == surface_id {
            self.pointer_capture_surface = 0;
            self.pointer_capture_button = 0;
        }
        if active && visible {
            let _ = self.set_focus(surface_id);
        } else if self.focused_surface == surface_id {
            self.focused_surface = 0;
            for surface in self.surfaces.iter_mut() {
                surface.active = false;
            }
            if wm_slot as usize >= MAX_ZDS_WM_SURFACES {
                let _ = self.emit(ZdsEventKind::FocusChanged, client_id, surface_id, 0, 0, 0, 0, 0);
            }
        }
        if (wm_slot as usize) < MAX_ZDS_WM_SURFACES {
            return true;
        }
        let kind = if !previous.is_valid() {
            ZdsEventKind::SurfaceRegistered
        } else {
            ZdsEventKind::SurfaceChanged
        };
        self.emit(kind, client_id, surface_id, 0, 0, visible as i32, bounds.x as i32, bounds.y as i32)
    }

    pub fn unregister_surface(&mut self, surface_id: u32) -> bool {
        if surface_id == 0 {
            return false;
        }
        let mut slot = 0usize;
        while slot < MAX_ZDS_SURFACES {
            let surface = self.surfaces[slot];
            if surface.is_valid() && surface.surface_id == surface_id {
                self.surfaces[slot] = ZdsSurface::EMPTY;
                if self.pointer_capture_surface == surface_id {
                    self.pointer_capture_surface = 0;
                    self.pointer_capture_button = 0;
                }
                if self.focused_surface == surface_id {
                    self.focused_surface = 0;
                    if surface.wm_slot as usize >= MAX_ZDS_WM_SURFACES {
                        let _ = self.emit(
                            ZdsEventKind::FocusChanged,
                            surface.client_id,
                            surface_id,
                            0,
                            0,
                            0,
                            0,
                            0,
                        );
                    }
                }
                if (surface.wm_slot as usize) < MAX_ZDS_WM_SURFACES {
                    return true;
                }
                return self.emit(
                    ZdsEventKind::SurfaceUnregistered,
                    surface.client_id,
                    surface_id,
                    0,
                    0,
                    0,
                    surface.bounds.x as i32,
                    surface.bounds.y as i32,
                );
            }
            slot += 1;
        }
        false
    }

    /// Raise a visible logical surface while preserving the relative order
    /// of all other visible surfaces. Fixed-capacity sorting avoids allocation.
    pub fn raise_surface(&mut self, surface_id: u32) -> bool {
        let mut target = MAX_ZDS_SURFACES;
        let mut count = 0usize;
        let mut order = [0usize; MAX_ZDS_SURFACES];
        let mut slot = 0usize;
        while slot < MAX_ZDS_SURFACES {
            let surface = self.surfaces[slot];
            if surface.is_valid() && surface.visible {
                if surface.surface_id == surface_id {
                    target = slot;
                }
                let mut insert_at = count;
                while insert_at > 0 {
                    let previous_slot = order[insert_at - 1];
                    let previous = self.surfaces[previous_slot];
                    if previous.z_index < surface.z_index
                        || (previous.z_index == surface.z_index && previous_slot < slot)
                    {
                        break;
                    }
                    order[insert_at] = previous_slot;
                    insert_at -= 1;
                }
                order[insert_at] = slot;
                count += 1;
            }
            slot += 1;
        }
        if target == MAX_ZDS_SURFACES {
            return false;
        }
        let mut index = 0usize;
        while index < count {
            self.surfaces[order[index]].z_index = index as u8;
            index += 1;
        }
        self.surfaces[target].z_index = count as u8;
        true
    }

    pub fn set_focus(&mut self, surface_id: u32) -> bool {
        let mut client_id = 0u32;
        let mut found = false;
        for surface in self.surfaces.iter() {
            if surface.is_valid() && surface.surface_id == surface_id && surface.visible {
                client_id = surface.client_id;
                found = true;
                break;
            }
        }
        if !found {
            return false;
        }
        let previous_focus = self.focused_surface;
        for surface in self.surfaces.iter_mut() {
            surface.active = surface.is_valid() && surface.surface_id == surface_id && surface.visible;
        }
        if previous_focus == surface_id {
            return true;
        }
        self.focused_surface = surface_id;
        let target_is_app = self.surfaces.iter().any(|surface| {
            surface.is_valid()
                && surface.surface_id == surface_id
                && surface.wm_slot as usize >= MAX_ZDS_WM_SURFACES
        });
        if target_is_app
            && !self.emit(ZdsEventKind::FocusChanged, client_id, surface_id, 0, 0, 1, 0, 0)
        {
            // The focus transition is not committed unless its lifecycle event
            // can be delivered. Restore the previous focus and active flags.
            self.focused_surface = previous_focus;
            for surface in self.surfaces.iter_mut() {
                surface.active = surface.is_valid()
                    && surface.surface_id == previous_focus
                    && surface.visible;
            }
            return false;
        }
        true
    }

    pub fn route_key(&mut self, code: u16, pressed: bool) -> bool {
        if self.focused_surface == 0 {
            return false;
        }
        let mut i = 0usize;
        while i < MAX_ZDS_SURFACES {
            let surface = self.surfaces[i];
            if surface.is_valid() && surface.surface_id == self.focused_surface && surface.visible {
                // Legacy WM input is consumed by the WM event loop itself.
                // Only app-owned surfaces receive events through EVENT_READ.
                if (surface.wm_slot as usize) < MAX_ZDS_WM_SURFACES {
                    return true;
                }
                return self.emit(
                    ZdsEventKind::Key,
                    surface.client_id,
                    surface.surface_id,
                    0,
                    code,
                    pressed as i32,
                    0,
                    0,
                );
            }
            i += 1;
        }
        false
    }

    pub fn hit_test(&self, x: u32, y: u32) -> Option<ZdsSurface> {
        let mut target: Option<ZdsSurface> = None;
        for surface in self.surfaces.iter() {
            if surface.contains(x, y)
                && target.map(|current| surface.z_index > current.z_index).unwrap_or(true)
            {
                target = Some(*surface);
            }
        }
        target
    }

    pub fn pointer_capture_slot(&self) -> Option<usize> {
        if self.pointer_capture_surface == 0 {
            return None;
        }
        self.surfaces.iter().find(|surface| {
            surface.is_valid()
                && surface.visible
                && surface.surface_id == self.pointer_capture_surface
        }).map(|surface| surface.wm_slot as usize)
    }

    pub fn route_pointer(&mut self, x: u32, y: u32, button: u16, pressed: bool) -> bool {
        let captured = self.pointer_capture_surface;
        let target = if captured != 0 {
            self.surfaces.iter().find(|surface| {
                surface.is_valid() && surface.visible && surface.surface_id == captured
            }).copied()
        } else {
            self.hit_test(x, y)
        };
        let Some(surface) = target else {
            self.pointer_capture_surface = 0;
            self.pointer_capture_button = 0;
            return false;
        };
        if pressed && button != 0 {
            self.pointer_capture_surface = surface.surface_id;
            self.pointer_capture_button = button;
            let _ = self.set_focus(surface.surface_id);
            let _ = self.raise_surface(surface.surface_id);
        }
        if (surface.wm_slot as usize) < MAX_ZDS_WM_SURFACES {
            let release_capture = !pressed
                && button != 0
                && self.pointer_capture_surface == surface.surface_id
                && self.pointer_capture_button == button;
            if release_capture {
                self.pointer_capture_surface = 0;
                self.pointer_capture_button = 0;
            }
            return true;
        }
        let release_capture = !pressed
            && button != 0
            && self.pointer_capture_surface == surface.surface_id
            && self.pointer_capture_button == button;
        let delivered = self.emit(
            if button == 0 { ZdsEventKind::PointerMove } else { ZdsEventKind::PointerButton },
            surface.client_id,
            surface.surface_id,
            0,
            button,
            pressed as i32,
            x as i32,
            y as i32,
        );
        if release_capture {
            self.pointer_capture_surface = 0;
            self.pointer_capture_button = 0;
        }
        delivered
    }

    pub fn pop_event(&mut self) -> Option<ZdsEvent> {
        self.events.pop()
    }

    /// Drain only events addressed to one logical client. Events for other
    /// clients remain queued in their original relative order. The caller
    /// supplies fixed storage, keeping this API allocation-free in no_std.
    pub fn drain_client_events(&mut self, client_id: u32, out: &mut [ZdsEvent]) -> usize {
        if client_id == 0 || out.is_empty() {
            return 0;
        }
        let pending = self.events.len();
        let mut written = 0usize;
        let mut scanned = 0usize;
        while scanned < pending {
            if let Some(event) = self.events.pop() {
                if event.client_id == client_id && written < out.len() {
                    out[written] = event;
                    written += 1;
                } else {
                    let _ = self.events.push(event);
                }
            }
            scanned += 1;
        }
        written
    }

    /// Drop queued events addressed to a disconnected client while
    /// preserving the relative order of every other client's events.
    pub fn discard_client_events(&mut self, client_id: u32) -> usize {
        if client_id == 0 {
            return 0;
        }
        let pending = self.events.len();
        let mut discarded = 0usize;
        let mut scanned = 0usize;
        while scanned < pending {
            if let Some(event) = self.events.pop() {
                if event.client_id == client_id {
                    discarded += 1;
                } else {
                    let _ = self.events.push(event);
                }
            }
            scanned += 1;
        }
        discarded
    }

    pub const fn dropped_events(&self) -> u32 {
        self.events.dropped()
    }

    pub const fn coalesced_events(&self) -> u32 {
        self.events.coalesced()
    }

    pub const fn pending_events(&self) -> usize {
        self.events.len()
    }

    pub const fn focused_surface(&self) -> u32 {
        self.focused_surface
    }

    pub fn focused_surface_slot(&self) -> Option<usize> {
        if self.focused_surface == 0 {
            return None;
        }
        self.surfaces.iter().find(|surface| {
            surface.is_valid() && surface.surface_id == self.focused_surface && surface.visible
        }).map(|surface| surface.wm_slot as usize)
    }


    pub fn display(&self, id: usize) -> Option<&ZdsDisplay> {
        self.displays.get(id).filter(|display| display.connected)
    }

    pub fn surface(&self, slot: usize) -> Option<&ZdsSurface> {
        self.surfaces.get(slot).filter(|surface| surface.is_valid())
    }
}

pub static mut ZDS: ZdsServer = ZdsServer::new();
