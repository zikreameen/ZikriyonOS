//! Allocation-free input-service core: source generations and bounded event delivery.
//! Hardware discovery and descriptor ownership belong to zik-inputd; this module
//! is the process-independent state machine and performs no syscalls.

pub const MAX_INPUT_SOURCES: usize = 3;
pub const INPUT_EVENT_CAPACITY: usize = 64;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum InputDeviceKind { Keyboard, Pointer, Touch }

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct InputSource {
    pub id: u8, pub kind: InputDeviceKind, pub generation: u32, pub connected: bool,
}
impl InputSource {
    const EMPTY: Self = Self { id: 0, kind: InputDeviceKind::Keyboard, generation: 0, connected: false };
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct NormalizedInputEvent {
    pub source_id: u8, pub source_generation: u32, pub kind: InputDeviceKind,
    pub seconds: i64, pub microseconds: i64, pub event_type: u16, pub code: u16, pub value: i32,
}
impl NormalizedInputEvent {
    const EMPTY: Self = Self {
        source_id: 0, source_generation: 0, kind: InputDeviceKind::Keyboard,
        seconds: 0, microseconds: 0, event_type: 0, code: 0, value: 0,
    };
    fn is_motion(self) -> bool { self.event_type == super::EV_REL || self.event_type == super::EV_ABS }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum InputServiceError { InvalidSource, InvalidGeneration, SourceAlreadyConnected, SourceNotConnected, StaleGeneration, QueueFull }

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct EvdevRecord {
    pub seconds: i64, pub microseconds: i64, pub event_type: u16, pub code: u16, pub value: i32,
}
impl From<super::EvdevEvent64> for EvdevRecord {
    fn from(e: super::EvdevEvent64) -> Self {
        Self { seconds: e.seconds, microseconds: e.microseconds, event_type: e.event_type, code: e.code, value: e.value }
    }
}

pub struct InputServiceState {
    sources: [InputSource; MAX_INPUT_SOURCES],
    next_generation: u32,
    queue: [NormalizedInputEvent; INPUT_EVENT_CAPACITY],
    queue_len: usize,
}
impl InputServiceState {
    pub const fn new() -> Self {
        Self {
            sources: [InputSource::EMPTY; MAX_INPUT_SOURCES], next_generation: 0,
            queue: [NormalizedInputEvent::EMPTY; INPUT_EVENT_CAPACITY], queue_len: 0,
        }
    }
    pub fn source(&self, id: u8) -> Option<InputSource> {
        self.sources.get(id as usize).copied().filter(|s| s.connected)
    }
    pub fn connect(&mut self, id: u8, kind: InputDeviceKind) -> Result<u32, InputServiceError> {
        let slot = self.sources.get_mut(id as usize).ok_or(InputServiceError::InvalidSource)?;
        if slot.connected { return Err(InputServiceError::SourceAlreadyConnected); }
        self.next_generation = self.next_generation.wrapping_add(1);
        if self.next_generation == 0 { self.next_generation = 1; }
        *slot = InputSource { id, kind, generation: self.next_generation, connected: true };
        Ok(slot.generation)
    }
    /// Register a source using the generation authenticated and assigned by
    /// the external input producer. A disconnected slot cannot be reopened with
    /// its previous generation, preventing delayed frames from a prior device
    /// incarnation from becoming valid after reconnect.
    pub fn connect_with_generation(
        &mut self,
        id: u8,
        kind: InputDeviceKind,
        generation: u32,
    ) -> Result<(), InputServiceError> {
        if generation == 0 { return Err(InputServiceError::InvalidGeneration); }
        let slot = self.sources.get_mut(id as usize).ok_or(InputServiceError::InvalidSource)?;
        if slot.connected { return Err(InputServiceError::SourceAlreadyConnected); }
        let generation_delta = generation.wrapping_sub(slot.generation);
        if slot.generation != 0 && (generation_delta == 0 || generation_delta >= 0x8000_0000) {
            return Err(InputServiceError::StaleGeneration);
        }
        *slot = InputSource { id, kind, generation, connected: true };
        Ok(())
    }
    pub fn disconnect(&mut self, id: u8, generation: u32) -> Result<(), InputServiceError> {
        let slot = self.sources.get_mut(id as usize).ok_or(InputServiceError::InvalidSource)?;
        if !slot.connected { return Err(InputServiceError::SourceNotConnected); }
        if slot.generation != generation { return Err(InputServiceError::StaleGeneration); }
        slot.connected = false;
        self.retain_events(|event| event.source_id != id || event.source_generation != generation);
        Ok(())
    }
    pub fn publish(&mut self, id: u8, generation: u32, event: EvdevRecord) -> Result<(), InputServiceError> {
        let source = self.source(id).ok_or(InputServiceError::SourceNotConnected)?;
        if source.generation != generation { return Err(InputServiceError::StaleGeneration); }
        let item = NormalizedInputEvent {
            source_id: id, source_generation: generation, kind: source.kind,
            seconds: event.seconds, microseconds: event.microseconds,
            event_type: event.event_type, code: event.code, value: event.value,
        };
        if self.queue_len == INPUT_EVENT_CAPACITY {
            if item.is_motion() { return Err(InputServiceError::QueueFull); }
            let Some(index) = self.queue[..self.queue_len].iter().position(|e| e.is_motion()) else {
                return Err(InputServiceError::QueueFull);
            };
            self.remove_at(index);
        }
        self.queue[self.queue_len] = item;
        self.queue_len += 1;
        Ok(())
    }
    pub fn pop(&mut self) -> Option<NormalizedInputEvent> {
        if self.queue_len == 0 { return None; }
        let item = self.queue[0];
        self.remove_at(0);
        Some(item)
    }
    pub const fn queued(&self) -> usize { self.queue_len }
    fn remove_at(&mut self, index: usize) {
        if index >= self.queue_len { return; }
        let mut i = index;
        while i + 1 < self.queue_len { self.queue[i] = self.queue[i + 1]; i += 1; }
        self.queue_len -= 1;
        self.queue[self.queue_len] = NormalizedInputEvent::EMPTY;
    }
    fn retain_events(&mut self, mut keep: impl FnMut(&NormalizedInputEvent) -> bool) {
        let mut i = 0;
        while i < self.queue_len {
            if keep(&self.queue[i]) { i += 1; } else { self.remove_at(i); }
        }
    }
}
