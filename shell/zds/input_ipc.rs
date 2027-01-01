//! Dedicated authenticated ZIN1 input-producer Unix socket.
//!
//! The listener is separate from app-surface IPC. Only the PID 1-managed
//! reserved input-service role may connect. Physical device ownership remains
//! with the WM until the producer event-consumption path is fully migrated.

use crate::input::producer::{InputProducerHub, InputProducerPeer};
use crate::input::protocol::InputWireMessage;
use crate::process::ProcessRegistry;
use crate::sys;
use crate::zds::{ZdsInputDeviceKind, ZDS};

const AF_UNIX: i32 = 1;
const SOCK_STREAM: i32 = 1;
const SOCK_NONBLOCK: i32 = 0o4000;
const SOCK_CLOEXEC: i32 = 0o2000000;
const EAGAIN: isize = -11;
const EINTR: isize = -4;
const SOCKET_PATH: &[u8] = b"/tmp/zikriyon-input.sock\0";
const RX_CAPACITY: usize = 256;

#[repr(C)]
struct SockAddrUn {
    family: u16,
    path: [u8; 108],
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum InputIpcError {
    SocketCreate(isize),
    Bind(isize),
    Chmod(isize),
    Listen(isize),
}

pub struct InputProducerServer {
    listener_fd: isize,
    client_fd: isize,
    peer: Option<InputProducerPeer>,
    hub: InputProducerHub,
    zds_generations: [u32; crate::input::service::MAX_INPUT_SOURCES],
    rejected_peers: u32,
    protocol_errors: u32,
}

impl InputProducerServer {
    pub const fn new() -> Self {
        Self {
            listener_fd: -1,
            client_fd: -1,
            peer: None,
            hub: InputProducerHub::new(),
            zds_generations: [0; crate::input::service::MAX_INPUT_SOURCES],
            rejected_peers: 0,
            protocol_errors: 0,
        }
    }

    pub const fn is_connected(&self) -> bool { self.client_fd >= 0 }
    pub const fn is_listening(&self) -> bool { self.listener_fd >= 0 }
    pub const fn rejected_peers(&self) -> u32 { self.rejected_peers }
    pub const fn protocol_errors(&self) -> u32 { self.protocol_errors }

    /// Create a root-only, nonblocking local stream endpoint.
    pub unsafe fn start(&mut self) -> Result<(), InputIpcError> {
        if self.listener_fd >= 0 { return Ok(()); }
        let _ = sys::unlink(SOCKET_PATH.as_ptr());
        let fd = sys::socket(AF_UNIX, SOCK_STREAM | SOCK_NONBLOCK | SOCK_CLOEXEC, 0);
        if fd < 0 { return Err(InputIpcError::SocketCreate(fd)); }

        let mut address = SockAddrUn { family: AF_UNIX as u16, path: [0; 108] };
        address.path[..SOCKET_PATH.len()].copy_from_slice(SOCKET_PATH);
        let length = core::mem::size_of::<u16>() + SOCKET_PATH.len();
        let bound = sys::bind(fd, &address as *const SockAddrUn as *const u8, length);
        if bound < 0 {
            let _ = sys::close(fd);
            return Err(InputIpcError::Bind(bound));
        }
        let chmod = sys::chmod(SOCKET_PATH.as_ptr(), 0o600);
        if chmod < 0 {
            let _ = sys::close(fd);
            let _ = sys::unlink(SOCKET_PATH.as_ptr());
            return Err(InputIpcError::Chmod(chmod));
        }
        let listening = sys::listen(fd, 1);
        if listening < 0 {
            let _ = sys::close(fd);
            let _ = sys::unlink(SOCKET_PATH.as_ptr());
            return Err(InputIpcError::Listen(listening));
        }
        self.listener_fd = fd;
        Ok(())
    }

    unsafe fn retire_sources(&mut self) {
        let mut id = 0usize;
        while id < self.zds_generations.len() {
            if self.zds_generations[id] != 0 {
                let kind = match id {
                    0 => ZdsInputDeviceKind::Keyboard,
                    1 => ZdsInputDeviceKind::Pointer,
                    _ => ZdsInputDeviceKind::Touch,
                };
                let _ = ZDS.sync_input_device(id as u8, kind, false);
                self.zds_generations[id] = 0;
            }
            id += 1;
        }
    }

    /// Stop the producer endpoint and retire all device generations.
    pub unsafe fn stop(&mut self) {
        self.disconnect();
        if self.listener_fd >= 0 { let _ = sys::close(self.listener_fd); }
        self.listener_fd = -1;
        let _ = sys::unlink(SOCKET_PATH.as_ptr());
    }

    unsafe fn disconnect(&mut self) {
        if self.client_fd >= 0 { let _ = sys::close(self.client_fd); }
        self.client_fd = -1;
        if let Some(peer) = self.peer {
            let _ = self.hub.disconnect(peer.pid, peer.process_generation);
        }
        self.peer = None;
        self.retire_sources();
    }

    /// Close a producer even if a child retained an inherited socket descriptor.
    pub unsafe fn process_exited(&mut self, pid: i32, generation: u32) {
        if self.peer.map(|p| p.pid == pid && p.process_generation == generation).unwrap_or(false) {
            self.disconnect();
        }
    }

    unsafe fn accept_ready(&mut self, registry: &ProcessRegistry) {
        if self.listener_fd < 0 || self.client_fd >= 0 { return; }
        loop {
            let fd = sys::accept4(
                self.listener_fd,
                core::ptr::null_mut(),
                core::ptr::null_mut(),
                SOCK_NONBLOCK | SOCK_CLOEXEC,
            );
            if fd == EAGAIN || fd == EINTR { break; }
            if fd < 0 { break; }
            let credentials = match crate::zds::ipc::read_peer_credentials(fd) {
                Ok(value) => value,
                Err(_) => {
                    self.rejected_peers = self.rejected_peers.saturating_add(1);
                    let _ = sys::close(fd);
                    continue;
                }
            };
            let authenticated = match crate::zds::ipc::authenticate_input_service_peer(credentials, registry) {
                Ok(value) => value,
                Err(_) => {
                    self.rejected_peers = self.rejected_peers.saturating_add(1);
                    let _ = sys::close(fd);
                    continue;
                }
            };
            let peer = InputProducerPeer {
                pid: authenticated.pid,
                uid: authenticated.uid,
                gid: authenticated.gid,
                app_id: authenticated.app_id,
                process_generation: authenticated.generation,
            };
            if self.hub.connect(peer).is_err() {
                self.rejected_peers = self.rejected_peers.saturating_add(1);
                let _ = sys::close(fd);
                continue;
            }
            self.peer = Some(peer);
            self.client_fd = fd;
            break;
        }
    }

    fn sync_source(&mut self, message: InputWireMessage) -> bool {
        match message {
            InputWireMessage::SourceConnected { source_id, kind, .. } => {
                let device_kind = match kind {
                    crate::input::service::InputDeviceKind::Keyboard => ZdsInputDeviceKind::Keyboard,
                    crate::input::service::InputDeviceKind::Pointer => ZdsInputDeviceKind::Pointer,
                    crate::input::service::InputDeviceKind::Touch => ZdsInputDeviceKind::Touch,
                };
                let existing = unsafe { ZDS.input_device(source_id as usize).copied() };
                if let Some(device) = existing {
                    if device.kind != device_kind { return false; }
                    self.zds_generations[source_id as usize] = device.generation;
                } else {
                    if !unsafe { ZDS.sync_input_device(source_id, device_kind, true) } { return false; }
                    self.zds_generations[source_id as usize] = unsafe {
                        ZDS.input_device(source_id as usize).map(|device| device.generation).unwrap_or(0)
                    };
                }
                self.zds_generations[source_id as usize] != 0
            }
            InputWireMessage::SourceDisconnected { source_id, kind, .. } => {
                let device_kind = match kind {
                    crate::input::service::InputDeviceKind::Keyboard => ZdsInputDeviceKind::Keyboard,
                    crate::input::service::InputDeviceKind::Pointer => ZdsInputDeviceKind::Pointer,
                    crate::input::service::InputDeviceKind::Touch => ZdsInputDeviceKind::Touch,
                };
                let ok = unsafe { ZDS.sync_input_device(source_id, device_kind, false) };
                self.zds_generations[source_id as usize] = 0;
                ok
            }
            InputWireMessage::Event(_) => true,
        }
    }

    /// Poll one authenticated producer. The hub preserves partial frames; this
    /// loop feeds coalesced suffixes before issuing another socket read.
    pub unsafe fn poll(&mut self, registry: &ProcessRegistry) {
        self.accept_ready(registry);
        if self.client_fd < 0 { return; }

        let mut bytes = [0u8; RX_CAPACITY];
        let received = sys::read(self.client_fd, bytes.as_mut_ptr(), bytes.len());
        if received == 0 {
            self.disconnect();
            return;
        }
        if received < 0 {
            if received != EAGAIN && received != EINTR { self.disconnect(); }
            return;
        }

        let mut offset = 0usize;
        while offset < received as usize {
            match self.hub.receive(&bytes[offset..received as usize]) {
                Ok((consumed, message)) => {
                    if consumed == 0 {
                        self.protocol_errors = self.protocol_errors.saturating_add(1);
                        self.disconnect();
                        return;
                    }
                    offset += consumed;
                    if let Some(message) = message {
                        if !self.sync_source(message) {
                            self.protocol_errors = self.protocol_errors.saturating_add(1);
                            self.disconnect();
                            return;
                        }
                    }
                }
                Err(_) => {
                    self.protocol_errors = self.protocol_errors.saturating_add(1);
                    self.disconnect();
                    return;
                }
            }
        }

    }

    /// Dispatch validated producer events after the WM has applied its existing
    /// cursor/touch coordinate normalization for this iteration.
    pub unsafe fn dispatch_events(&mut self) {
        while let Some(event) = self.hub.pop_event() {
            let Some(generation) = self.zds_generation(event.source_id) else { continue; };
            match event.kind {
                crate::input::service::InputDeviceKind::Keyboard => {
                    if event.event_type == crate::input::EV_KEY {
                        let _ = ZDS.route_key_from_device(
                            event.source_id, generation, event.code, event.value != 0,
                        );
                    }
                }
                crate::input::service::InputDeviceKind::Pointer => {
                    if event.event_type == crate::input::EV_REL && (event.code == 0 || event.code == 1) {
                        let _ = ZDS.route_pointer_from_device(
                            event.source_id, generation,
                            crate::wm::pointer_position().0, crate::wm::pointer_position().1,
                            0, false,
                        );
                    } else if event.event_type == crate::input::EV_KEY && (272..=276).contains(&event.code) {
                        if ZDS.route_pointer_from_device(
                            event.source_id, generation,
                            crate::wm::pointer_position().0, crate::wm::pointer_position().1,
                            event.code, event.value != 0,
                        ) && event.value != 0 {
                            let _ = crate::zds::ipc::SERVER.sync_focus_to_zdm();
                        }
                    }
                }
                crate::input::service::InputDeviceKind::Touch => {
                    if event.event_type == crate::input::EV_ABS && (event.code == 0 || event.code == 1) {
                        if event.code == 1 {
                            let position = crate::wm::pointer_position();
                            let _ = ZDS.route_pointer_from_device(
                                event.source_id, generation, position.0, position.1, 0, false,
                            );
                        }
                    } else if event.event_type == crate::input::EV_KEY && event.code == 330 {
                        let position = crate::wm::pointer_position();
                        if ZDS.route_pointer_from_device(
                            event.source_id, generation, position.0, position.1, 272, event.value != 0,
                        ) && event.value != 0 {
                            let _ = crate::zds::ipc::SERVER.sync_focus_to_zdm();
                        }
                    }
                }
            }
        }
    }

    pub fn zds_generation(&self, source_id: u8) -> Option<u32> {
        self.zds_generations.get(source_id as usize).copied().filter(|g| *g != 0)
    }
}

pub static mut SERVER: InputProducerServer = InputProducerServer::new();
