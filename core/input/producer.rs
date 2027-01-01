//! Authenticated ZIN1 producer session and bounded frame dispatch.
//!
//! This is the transport-independent server half. The ZDS Unix-socket accept
//! loop must first verify SO_PEERCRED and PID 1's process registry, then pass
//! the resulting peer identity here. No wire-provided PID or role is trusted.

use super::protocol::{decode, InputStreamDecoder, InputStreamError, InputWireMessage, ZIN_MAX_FRAME_LEN};
use super::service::{EvdevRecord, InputServiceError, InputServiceState, NormalizedInputEvent};

pub const INPUT_SERVICE_APP_ID: u16 = 0x0100;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct InputProducerPeer {
    pub pid: i32,
    pub uid: u32,
    pub gid: u32,
    pub app_id: u16,
    pub process_generation: u32,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum InputProducerError {
    UntrustedPeer,
    AlreadyConnected,
    NotConnected,
    Stream(InputStreamError),
    InvalidFrame,
    Source(InputServiceError),
    KindMismatch,
}

/// WM/ZDS action derived from a validated producer event. Coordinates are
/// intentionally omitted: the WM applies its established pointer/touch
/// normalization before these actions are committed to ZDS.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum InputRouteAction {
    Key { source_id: u8, code: u16, pressed: bool },
    PointerMove { source_id: u8 },
    PointerButton { source_id: u8, button: u16, pressed: bool },
    TouchMove { source_id: u8 },
    TouchButton { source_id: u8, pressed: bool },
}

pub fn classify_input_event(event: NormalizedInputEvent) -> Option<InputRouteAction> {
    use super::service::InputDeviceKind;
    match event.kind {
        InputDeviceKind::Keyboard if event.event_type == super::EV_KEY =>
            Some(InputRouteAction::Key {
                source_id: event.source_id, code: event.code, pressed: event.value != 0,
            }),
        InputDeviceKind::Pointer if event.event_type == super::EV_REL
            && (event.code == 0 || event.code == 1) =>
            Some(InputRouteAction::PointerMove { source_id: event.source_id }),
        InputDeviceKind::Pointer if event.event_type == super::EV_KEY
            && (272..=276).contains(&event.code) =>
            Some(InputRouteAction::PointerButton {
                source_id: event.source_id, button: event.code, pressed: event.value != 0,
            }),
        InputDeviceKind::Touch if event.event_type == super::EV_ABS
            && event.code == 1 =>
            Some(InputRouteAction::TouchMove { source_id: event.source_id }),
        InputDeviceKind::Touch if event.event_type == super::EV_KEY
            && (event.code == 330 || (272..=276).contains(&event.code)) =>
            Some(InputRouteAction::TouchButton {
                source_id: event.source_id, pressed: event.value != 0,
            }),
        _ => None,
    }
}

pub struct InputProducerHub {
    peer: Option<InputProducerPeer>,
    decoder: InputStreamDecoder,
    sources: InputServiceState,
    last_process_generation: u32,
}

impl InputProducerHub {
    pub const fn new() -> Self {
        Self { peer: None, decoder: InputStreamDecoder::new(), sources: InputServiceState::new(), last_process_generation: 0 }
    }

    pub fn connect(&mut self, peer: InputProducerPeer) -> Result<(), InputProducerError> {
        if peer.pid <= 1 || peer.uid != 0 || peer.gid != 0
            || peer.app_id != INPUT_SERVICE_APP_ID || peer.process_generation == 0
        {
            return Err(InputProducerError::UntrustedPeer);
        }
        if self.peer.is_some() { return Err(InputProducerError::AlreadyConnected); }
        self.decoder.reset();
        // PID 1's process generation authenticates a fresh daemon incarnation.
        // A new incarnation starts a fresh source-generation namespace; a
        // reconnect by the same process must continue advancing old generations.
        if self.last_process_generation != peer.process_generation {
            self.sources = InputServiceState::new();
            self.last_process_generation = peer.process_generation;
        }
        self.peer = Some(peer);
        Ok(())
    }

    /// Retire the exact authenticated process incarnation. A restarted daemon
    /// must authenticate again and cannot inherit the prior producer session.
    pub fn disconnect(&mut self, pid: i32, process_generation: u32) -> Result<(), InputProducerError> {
        let peer = self.peer.ok_or(InputProducerError::NotConnected)?;
        if peer.pid != pid || peer.process_generation != process_generation {
            return Err(InputProducerError::UntrustedPeer);
        }
        let mut id = 0u8;
        while (id as usize) < super::service::MAX_INPUT_SOURCES {
            if let Some(source) = self.sources.source(id) {
                let _ = self.sources.disconnect(id, source.generation);
            }
            id += 1;
        }
        self.decoder.reset();
        self.peer = None;
        Ok(())
    }

    /// Consume up to one complete frame. The caller retains input[consumed..]
    /// and calls again for coalesced frames; partial frames remain buffered.
    pub fn receive(&mut self, input: &[u8]) -> Result<(usize, Option<InputWireMessage>), InputProducerError> {
        if self.peer.is_none() { return Err(InputProducerError::NotConnected); }
        let mut frame = [0u8; ZIN_MAX_FRAME_LEN];
        let (consumed, complete) = self.decoder.feed(input, &mut frame)
            .map_err(InputProducerError::Stream)?;
        let Some(length) = complete else { return Ok((consumed, None)); };
        let message = decode(&frame[..length]).map_err(|_| InputProducerError::InvalidFrame)?;
        match message {
            InputWireMessage::SourceConnected { source_id, kind, generation } => {
                self.sources.connect_with_generation(source_id, kind, generation)
                    .map_err(InputProducerError::Source)?;
            }
            InputWireMessage::SourceDisconnected { source_id, kind, generation } => {
                let source = self.sources.source(source_id).ok_or(
                    InputProducerError::Source(InputServiceError::SourceNotConnected)
                )?;
                if source.kind != kind { return Err(InputProducerError::KindMismatch); }
                self.sources.disconnect(source_id, generation).map_err(InputProducerError::Source)?;
            }
            InputWireMessage::Event(event) => {
                let source = self.sources.source(event.source_id).ok_or(
                    InputProducerError::Source(InputServiceError::SourceNotConnected)
                )?;
                if source.kind != event.kind { return Err(InputProducerError::KindMismatch); }
                self.sources.publish(
                    event.source_id,
                    event.source_generation,
                    EvdevRecord {
                        seconds: event.seconds,
                        microseconds: event.microseconds,
                        event_type: event.event_type,
                        code: event.code,
                        value: event.value,
                    },
                ).map_err(InputProducerError::Source)?;
            }
        }
        Ok((consumed, Some(message)))
    }

    pub fn pop_event(&mut self) -> Option<NormalizedInputEvent> { self.sources.pop() }
    pub const fn authenticated_peer(&self) -> Option<InputProducerPeer> { self.peer }
    pub fn source_generation(&self, id: u8) -> Option<u32> {
        self.sources.source(id).map(|source| source.generation)
    }
}
