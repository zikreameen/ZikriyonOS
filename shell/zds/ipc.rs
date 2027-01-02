//! Kernel-authenticated ZDS AF_UNIX transport and request dispatcher.
//!
//! The listener accepts only PID 1-managed root-owned peers after SO_PEERCRED
//! verification. Surface requests are dispatched through the lease-backed bridge;
//! wire identities and compositor slots are always server-derived.

use crate::process::ProcessRegistry;
use crate::sys;
#[cfg(not(test))]
use crate::zds::bridge::{ZdsAppSurfaceBridge, ZdsSurfaceBridgeError};
#[cfg(not(test))]
use crate::compositor::Rect;

pub const SOL_SOCKET: i32 = 1;
pub const SO_PEERCRED: i32 = 17;

pub const MAX_ZDS_IPC_CLIENTS: usize = 7;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ZdsClientSession {
    pub pid: i32,
    pub app_id: u16,
    pub process_generation: u32,
    pub client_id: u32,
}

impl ZdsClientSession {
    pub const EMPTY: Self = Self { pid: 0, app_id: 0, process_generation: 0, client_id: 0 };
    pub const fn is_valid(self) -> bool { self.pid > 1 && self.app_id != 0 && self.client_id != 0 }
}

/// Fixed-capacity table populated only after kernel credential verification.
pub struct ZdsClientRegistry {
    sessions: [ZdsClientSession; MAX_ZDS_IPC_CLIENTS],
    len: usize,
}

impl ZdsClientRegistry {
    pub const fn new() -> Self {
        Self { sessions: [ZdsClientSession::EMPTY; MAX_ZDS_IPC_CLIENTS], len: 0 }
    }

    pub const fn len(&self) -> usize { self.len }
    pub const fn is_full(&self) -> bool { self.len == MAX_ZDS_IPC_CLIENTS }

    pub fn register(&mut self, peer: ZdsAuthenticatedPeer) -> Option<ZdsClientSession> {
        if peer.pid <= 1 || peer.uid != 0 || peer.gid != 0
            || peer.app_id == 0 || peer.generation == 0 || peer.client_id == 0
            || self.sessions.iter().any(|s| s.is_valid() && (s.pid == peer.pid || s.client_id == peer.client_id))
        {
            return None;
        }
        let slot = self.sessions.iter().position(|s| !s.is_valid())?;
        let session = ZdsClientSession {
            pid: peer.pid,
            app_id: peer.app_id,
            process_generation: peer.generation,
            client_id: peer.client_id,
        };
        self.sessions[slot] = session;
        self.len += 1;
        Some(session)
    }

    pub fn lookup_client(&self, client_id: u32) -> Option<ZdsClientSession> {
        self.sessions.iter().copied().find(|s| s.is_valid() && s.client_id == client_id)
    }

    pub fn lookup_pid(&self, pid: i32) -> Option<ZdsClientSession> {
        self.sessions.iter().copied().find(|s| s.is_valid() && s.pid == pid)
    }

    pub fn is_authorized(&self, client_id: u32, process_generation: u32) -> bool {
        self.lookup_client(client_id)
            .map(|s| s.process_generation == process_generation)
            .unwrap_or(false)
    }

    pub fn remove(&mut self, client_id: u32) -> Option<ZdsClientSession> {
        let slot = self.sessions.iter().position(|s| s.is_valid() && s.client_id == client_id)?;
        let session = self.sessions[slot];
        self.sessions[slot] = ZdsClientSession::EMPTY;
        self.len -= 1;
        Some(session)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(C)]
pub struct ZdsPeerCredentials {
    pub pid: i32,
    pub uid: u32,
    pub gid: u32,
}

impl ZdsPeerCredentials {
    pub const EMPTY: Self = Self { pid: 0, uid: u32::MAX, gid: u32::MAX };
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ZdsAuthenticatedPeer {
    pub pid: i32,
    pub uid: u32,
    pub gid: u32,
    pub app_id: u16,
    pub generation: u32,
    /// Server-derived identity. Never accepted from the wire protocol.
    pub client_id: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ZdsPeerAuthError {
    InvalidSocket,
    CredentialReadFailed(isize),
    InvalidCredentialLength,
    UntrustedCredentials,
    UnmanagedProcess,
    WrongProcessRole,
}

/// Query credentials from the kernel. A peer cannot override these fields in a
/// ZDS message; SO_PEERCRED is attached to the accepted AF_UNIX connection.
pub unsafe fn read_peer_credentials(fd: isize) -> Result<ZdsPeerCredentials, ZdsPeerAuthError> {
    if fd < 0 { return Err(ZdsPeerAuthError::InvalidSocket); }
    let mut credentials = ZdsPeerCredentials::EMPTY;
    let mut length = core::mem::size_of::<ZdsPeerCredentials>() as u32;
    let result = sys::getsockopt(
        fd,
        SOL_SOCKET,
        SO_PEERCRED,
        &mut credentials as *mut ZdsPeerCredentials as *mut u8,
        &mut length,
    );
    if result < 0 { return Err(ZdsPeerAuthError::CredentialReadFailed(result)); }
    if length as usize != core::mem::size_of::<ZdsPeerCredentials>() {
        return Err(ZdsPeerAuthError::InvalidCredentialLength);
    }
    Ok(credentials)
}

/// Only PID 1-launched, root-owned app processes receive a ZDS client identity.
/// The identity token is derived from the process manager's generation record.
pub fn authenticate_peer(
    credentials: ZdsPeerCredentials,
    registry: &ProcessRegistry,
) -> Result<ZdsAuthenticatedPeer, ZdsPeerAuthError> {
    if credentials.pid <= 1 || credentials.uid != 0 || credentials.gid != 0 {
        return Err(ZdsPeerAuthError::UntrustedCredentials);
    }
    let record = registry.lookup(credentials.pid).ok_or(ZdsPeerAuthError::UnmanagedProcess)?;
    // The physical input service is a privileged producer, not a surface-owning
    // application. Keep it out of the ordinary app IPC endpoint until its dedicated
    // producer transport and capability checks are active.
    if record.app_id == crate::process::PROCESS_APP_ID_INPUT_SERVICE {
        return Err(ZdsPeerAuthError::WrongProcessRole);
    }
    Ok(ZdsAuthenticatedPeer {
        pid: credentials.pid,
        uid: credentials.uid,
        gid: credentials.gid,
        app_id: record.app_id,
        generation: record.generation,
        client_id: record.generation,
    })
}

/// Authenticate the dedicated physical input-service role. This is intentionally
/// separate from app-surface authentication: only the reserved PID 1-managed
/// process identity may produce hardware input frames.
pub fn authenticate_input_service_peer(
    credentials: ZdsPeerCredentials,
    registry: &ProcessRegistry,
) -> Result<ZdsAuthenticatedPeer, ZdsPeerAuthError> {
    if credentials.pid <= 1 || credentials.uid != 0 || credentials.gid != 0 {
        return Err(ZdsPeerAuthError::UntrustedCredentials);
    }
    let record = registry.lookup(credentials.pid).ok_or(ZdsPeerAuthError::UnmanagedProcess)?;
    if record.app_id != crate::process::PROCESS_APP_ID_INPUT_SERVICE {
        return Err(ZdsPeerAuthError::WrongProcessRole);
    }
    Ok(ZdsAuthenticatedPeer {
        pid: credentials.pid,
        uid: credentials.uid,
        gid: credentials.gid,
        app_id: record.app_id,
        generation: record.generation,
        client_id: record.generation,
    })
}

/// Complete authentication helper for an accepted local stream socket.
pub unsafe fn authenticate_socket(
    fd: isize,
    registry: &ProcessRegistry,
) -> Result<ZdsAuthenticatedPeer, ZdsPeerAuthError> {
    let credentials = read_peer_credentials(fd)?;
    authenticate_peer(credentials, registry)
}


const AF_UNIX: i32 = 1;
const SOCK_STREAM: i32 = 1;
const SOCK_NONBLOCK: i32 = 0o4000;
const SOCK_CLOEXEC: i32 = 0o2000000;
const EAGAIN: isize = -11;
const EINTR: isize = -4;
const RESPONSE_LEN: usize = 22;
const RESPONSE_HANDLE_LEN: usize = 26;
#[cfg(not(test))]
const EVENT_RESPONSE_MAX: usize = crate::zds::protocol::ZDS_MAX_EVENT_RESPONSE_BATCH;
#[cfg(not(test))]
const EVENT_WIRE_LEN: usize = 24;
const STATUS_OK: u16 = 0;
const STATUS_UNSUPPORTED: u16 = 1;
const STATUS_PROTOCOL_ERROR: u16 = 2;
const STATUS_DENIED: u16 = 3;
const STATUS_INVALID: u16 = 4;
const STATUS_NO_RESOURCES: u16 = 5;
const SOCKET_PATH: &[u8] = b"/tmp/zikriyon-zds.sock\0";

#[repr(C)]
struct SockAddrUn {
    family: u16,
    path: [u8; 108],
}

#[derive(Clone, Copy)]
struct ZdsIpcClient {
    fd: isize,
    session: ZdsClientSession,
    rx: [u8; crate::zds::protocol::ZDS_MAX_MESSAGE_LEN],
    rx_len: usize,
    tx: [u8; crate::zds::protocol::ZDS_MAX_MESSAGE_LEN],
    tx_len: usize,
    tx_offset: usize,
    hello_complete: bool,
}

impl ZdsIpcClient {
    const EMPTY: Self = Self {
        fd: -1,
        session: ZdsClientSession::EMPTY,
        rx: [0; crate::zds::protocol::ZDS_MAX_MESSAGE_LEN],
        rx_len: 0,
        tx: [0; crate::zds::protocol::ZDS_MAX_MESSAGE_LEN],
        tx_len: 0,
        tx_offset: 0,
        hello_complete: false,
    };
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ZdsIpcServerError {
    SocketCreate(isize),
    Bind(isize),
    Chmod(isize),
    Listen(isize),
}

pub struct ZdsIpcServer {
    listener_fd: isize,
    sessions: ZdsClientRegistry,
    #[cfg(not(test))]
    bridge: ZdsAppSurfaceBridge,
    clients: [ZdsIpcClient; MAX_ZDS_IPC_CLIENTS],
    rejected_peers: u32,
    protocol_errors: u32,
}

impl ZdsIpcServer {
    pub const fn new() -> Self {
        Self {
            listener_fd: -1,
            sessions: ZdsClientRegistry::new(),
            #[cfg(not(test))]
            bridge: ZdsAppSurfaceBridge::new(),
            clients: [ZdsIpcClient::EMPTY; MAX_ZDS_IPC_CLIENTS],
            rejected_peers: 0,
            protocol_errors: 0,
        }
    }

    #[cfg(not(test))]
    pub unsafe fn sync_focus_to_zdm(&mut self) -> bool {
        self.bridge.sync_focus(&mut crate::zdm::ZDM, &crate::zds::ZDS)
    }

    pub const fn active_clients(&self) -> usize { self.sessions.len() }

    /// Copy the listener and active client descriptors into the WM's poll set.
    /// This lets app IPC wake the compositor immediately instead of waiting for
    /// the next 60 Hz input tick between every bounded protocol request.
    pub fn append_poll_descriptors(&self, out: &mut [crate::sys::PollFd]) -> usize {
        let mut count = 0usize;
        if self.listener_fd >= 0 && count < out.len() {
            out[count] = crate::sys::PollFd { fd: self.listener_fd as i32, events: 1, revents: 0 };
            count += 1;
        }
        let mut index = 0usize;
        while index < self.clients.len() && count < out.len() {
            let client = self.clients[index];
            if client.fd >= 0 {
                let events = if client.tx_offset < client.tx_len { 4 } else { 1 };
                out[count] = crate::sys::PollFd { fd: client.fd as i32, events, revents: 0 };
                count += 1;
            }
            index += 1;
        }
        count
    }

    pub const fn rejected_peers(&self) -> u32 { self.rejected_peers }
    pub const fn protocol_errors(&self) -> u32 { self.protocol_errors }

    /// Bind a root-only local stream endpoint. Apps still need to be PID 1-managed
    /// and pass SO_PEERCRED before a session slot is created.
    pub unsafe fn start(&mut self) -> Result<(), ZdsIpcServerError> {
        if self.listener_fd >= 0 { return Ok(()); }
        let _ = sys::unlink(SOCKET_PATH.as_ptr());
        let fd = sys::socket(
            AF_UNIX,
            SOCK_STREAM | SOCK_NONBLOCK | SOCK_CLOEXEC,
            0,
        );
        if fd < 0 { return Err(ZdsIpcServerError::SocketCreate(fd)); }

        let mut address = SockAddrUn { family: AF_UNIX as u16, path: [0; 108] };
        let path_len = SOCKET_PATH.len();
        address.path[..path_len].copy_from_slice(SOCKET_PATH);
        let address_len = core::mem::size_of::<u16>() + path_len;
        let bound = sys::bind(fd, &address as *const SockAddrUn as *const u8, address_len);
        if bound < 0 {
            let _ = sys::close(fd);
            return Err(ZdsIpcServerError::Bind(bound));
        }
        let permissioned = sys::chmod(SOCKET_PATH.as_ptr(), 0o600);
        if permissioned < 0 {
            let _ = sys::close(fd);
            let _ = sys::unlink(SOCKET_PATH.as_ptr());
            return Err(ZdsIpcServerError::Chmod(permissioned));
        }
        let listening = sys::listen(fd, MAX_ZDS_IPC_CLIENTS as i32);
        if listening < 0 {
            let _ = sys::close(fd);
            let _ = sys::unlink(SOCKET_PATH.as_ptr());
            return Err(ZdsIpcServerError::Listen(listening));
        }
        self.listener_fd = fd;
        Ok(())
    }

    /// Stop the listener and retire every connected app session.
    pub unsafe fn stop(&mut self) {
        let mut index = 0usize;
        while index < MAX_ZDS_IPC_CLIENTS {
            self.disconnect(index);
            index += 1;
        }
        if self.listener_fd >= 0 { let _ = sys::close(self.listener_fd); }
        self.listener_fd = -1;
        let _ = sys::unlink(SOCKET_PATH.as_ptr());
    }

    fn disconnect(&mut self, index: usize) {
        if index >= MAX_ZDS_IPC_CLIENTS { return; }
        let client = self.clients[index];
        if client.fd >= 0 {
            unsafe { let _ = sys::close(client.fd); }
            // The bridge revokes exact allocator leases, unregisters logical
            // surfaces, and discards only this client's pending events.
            #[cfg(not(test))]
            unsafe {
                let mut retired = [
                    crate::zds::capability::ZdsSurfaceGrant::EMPTY;
                    crate::zdm::MAX_ZDM_APP_SURFACES
                ];
                let _ = self.bridge.disconnect(
                    &mut crate::zdm::ZDM,
                    &mut crate::zds::ZDS,
                    client.session.client_id,
                    client.session.process_generation,
                    &mut retired,
                );
            }
            let _ = self.sessions.remove(client.session.client_id);
        }
        self.clients[index] = ZdsIpcClient::EMPTY;
    }

    /// Force-retire sessions owned by an exact PID/process-generation pair.
    /// This closes inherited socket copies when a managed app exits, even if a
    /// descendant accidentally kept the stream descriptor alive.
    pub fn process_exited(&mut self, pid: i32, process_generation: u32) {
        if pid <= 1 || process_generation == 0 { return; }
        let mut index = 0usize;
        while index < MAX_ZDS_IPC_CLIENTS {
            let session = self.clients[index].session;
            if self.clients[index].fd >= 0
                && session.pid == pid
                && session.process_generation == process_generation
            {
                self.disconnect(index);
            }
            index += 1;
        }
    }

    unsafe fn accept_ready(&mut self, registry: &ProcessRegistry) {
        if self.listener_fd < 0 { return; }
        loop {
            let fd = sys::accept4(
                self.listener_fd,
                core::ptr::null_mut(),
                core::ptr::null_mut(),
                SOCK_NONBLOCK | SOCK_CLOEXEC,
            );
            if fd == EAGAIN || fd == EINTR { break; }
            if fd < 0 { break; }
            let peer = match authenticate_socket(fd, registry) {
                Ok(peer) => peer,
                Err(_) => {
                    self.rejected_peers = self.rejected_peers.saturating_add(1);
                    let _ = sys::close(fd);
                    continue;
                }
            };
            let Some(session) = self.sessions.register(peer) else {
                self.rejected_peers = self.rejected_peers.saturating_add(1);
                let _ = sys::close(fd);
                continue;
            };
            if let Some(slot) = self.clients.iter_mut().find(|slot| slot.fd < 0) {
                *slot = ZdsIpcClient { fd, session, ..ZdsIpcClient::EMPTY };
            } else {
                let _ = self.sessions.remove(session.client_id);
                let _ = sys::close(fd);
            }
        }
    }

    fn queue_response(client: &mut ZdsIpcClient, request_id: u32, status: u16) {
        let frame = &mut client.tx;
        frame[0..4].copy_from_slice(b"ZDS1");
        frame[4..6].copy_from_slice(&1u16.to_le_bytes());
        frame[6..8].copy_from_slice(&0x8000u16.to_le_bytes());
        frame[8..12].copy_from_slice(&(RESPONSE_LEN as u32).to_le_bytes());
        frame[12..16].copy_from_slice(&request_id.to_le_bytes());
        frame[16..20].copy_from_slice(&0u32.to_le_bytes());
        frame[20..22].copy_from_slice(&status.to_le_bytes());
        client.tx_len = RESPONSE_LEN;
        client.tx_offset = 0;
    }

    fn queue_response_with_handle(
        client: &mut ZdsIpcClient,
        request_id: u32,
        status: u16,
        handle: u32,
    ) {
        let frame = &mut client.tx;
        frame[0..4].copy_from_slice(b"ZDS1");
        frame[4..6].copy_from_slice(&1u16.to_le_bytes());
        frame[6..8].copy_from_slice(&0x8000u16.to_le_bytes());
        frame[8..12].copy_from_slice(&(RESPONSE_HANDLE_LEN as u32).to_le_bytes());
        frame[12..16].copy_from_slice(&request_id.to_le_bytes());
        frame[16..20].copy_from_slice(&0u32.to_le_bytes());
        frame[20..22].copy_from_slice(&status.to_le_bytes());
        frame[22..26].copy_from_slice(&handle.to_le_bytes());
        client.tx_len = RESPONSE_HANDLE_LEN;
        client.tx_offset = 0;
    }

    #[cfg(not(test))]
    fn queue_event_response(
        client: &mut ZdsIpcClient,
        request_id: u32,
        status: u16,
        events: &[crate::zds::ZdsEvent],
    ) {
        let count = events.len().min(EVENT_RESPONSE_MAX);
        let message_len = 24 + count * EVENT_WIRE_LEN;
        let frame = &mut client.tx;
        frame[0..4].copy_from_slice(b"ZDS1");
        frame[4..6].copy_from_slice(&1u16.to_le_bytes());
        frame[6..8].copy_from_slice(&0x8000u16.to_le_bytes());
        frame[8..12].copy_from_slice(&(message_len as u32).to_le_bytes());
        frame[12..16].copy_from_slice(&request_id.to_le_bytes());
        frame[16..20].copy_from_slice(&0u32.to_le_bytes());
        frame[20..22].copy_from_slice(&status.to_le_bytes());
        frame[22..24].copy_from_slice(&(count as u16).to_le_bytes());

        let mut index = 0usize;
        while index < count {
            let event = events[index];
            let offset = 24 + index * EVENT_WIRE_LEN;
            frame[offset] = event.kind as u8;
            frame[offset + 1] = event.display_id;
            frame[offset + 2..offset + 4].copy_from_slice(&event.code.to_le_bytes());
            frame[offset + 4..offset + 8].copy_from_slice(&event.value.to_le_bytes());
            frame[offset + 8..offset + 12].copy_from_slice(&event.x.to_le_bytes());
            frame[offset + 12..offset + 16].copy_from_slice(&event.y.to_le_bytes());
            frame[offset + 16..offset + 20].copy_from_slice(&event.sequence.to_le_bytes());
            frame[offset + 20..offset + 24].copy_from_slice(&event.surface_id.to_le_bytes());
            index += 1;
        }
        client.tx_len = message_len;
        client.tx_offset = 0;
    }

    #[cfg(not(test))]
    fn bridge_status(error: ZdsSurfaceBridgeError) -> u16 {
        match error {
            ZdsSurfaceBridgeError::NotOwner | ZdsSurfaceBridgeError::PermissionDenied => STATUS_DENIED,
            ZdsSurfaceBridgeError::InvalidIdentity | ZdsSurfaceBridgeError::InvalidGeometry
            | ZdsSurfaceBridgeError::PixelWrite(crate::zdm::ZdmPixelWriteError::InvalidSlot)
            | ZdsSurfaceBridgeError::PixelWrite(crate::zdm::ZdmPixelWriteError::EmptyWrite)
            | ZdsSurfaceBridgeError::PixelWrite(crate::zdm::ZdmPixelWriteError::OutOfBounds) => STATUS_INVALID,
            ZdsSurfaceBridgeError::PixelWrite(crate::zdm::ZdmPixelWriteError::SurfaceUnavailable)
            | ZdsSurfaceBridgeError::NoSlots | ZdsSurfaceBridgeError::NoSurfaceIds
            | ZdsSurfaceBridgeError::ZdmUnavailable | ZdsSurfaceBridgeError::ZdsUnavailable => STATUS_NO_RESOURCES,
        }
    }

    #[cfg(not(test))]
    unsafe fn dispatch_request(
        &mut self,
        index: usize,
        session: ZdsClientSession,
        message: crate::zds::protocol::ZdsDecodedRequest,
    ) {
        use crate::zds::protocol::ZdsRequest;
        let request_id = message.header.request_id;
        let mut status = STATUS_UNSUPPORTED;
        let mut returned_handle = None;

        match message.request {
            ZdsRequest::Hello => status = STATUS_PROTOCOL_ERROR,
            ZdsRequest::SurfaceCreate(request) => {
                if request.format != 0 {
                    status = STATUS_UNSUPPORTED;
                } else {
                    match self.bridge.create(
                        &mut crate::zdm::ZDM,
                        &mut crate::zds::ZDS,
                        session.client_id,
                        session.app_id,
                        session.process_generation,
                        Rect::new(request.x, request.y, request.width, request.height),
                        request.visible,
                    ) {
                        Ok(grant) => {
                            status = STATUS_OK;
                            returned_handle = Some(grant.surface_id);
                        }
                        Err(error) => status = Self::bridge_status(error),
                    }
                }
            }
            ZdsRequest::SurfaceUpdate(request) => {
                status = match self.bridge.update(
                    &mut crate::zdm::ZDM,
                    &mut crate::zds::ZDS,
                    session.client_id,
                    session.app_id,
                    session.process_generation,
                    request.handle,
                    Rect::new(request.x, request.y, request.width, request.height),
                    request.visible,
                ) {
                    Ok(()) => STATUS_OK,
                    Err(error) => Self::bridge_status(error),
                };
            }
            ZdsRequest::SurfaceDestroy { handle } => {
                status = match self.bridge.destroy(
                    &mut crate::zdm::ZDM,
                    &mut crate::zds::ZDS,
                    session.client_id,
                    session.app_id,
                    session.process_generation,
                    handle,
                ) {
                    Ok(()) => STATUS_OK,
                    Err(error) => Self::bridge_status(error),
                };
            }
            ZdsRequest::FocusRequest { handle } => {
                status = match self.bridge.focus(
                    &mut crate::zdm::ZDM,
                    &mut crate::zds::ZDS,
                    session.client_id,
                    session.app_id,
                    session.process_generation,
                    handle,
                ) {
                    Ok(()) => STATUS_OK,
                    Err(error) => Self::bridge_status(error),
                };
            }
            ZdsRequest::SurfacePixels(request) => {
                let len = request.data_len as usize;
                status = match self.bridge.write_pixels(
                    &mut crate::zdm::ZDM,
                    session.client_id,
                    session.app_id,
                    session.process_generation,
                    request.handle,
                    request.offset as usize,
                    &request.data[..len],
                ) {
                    Ok(()) => STATUS_OK,
                    Err(error) => Self::bridge_status(error),
                };
            }
            ZdsRequest::EventRead { max_events } => {
                let mut events = [crate::zds::ZdsEvent::EMPTY; EVENT_RESPONSE_MAX];
                let capacity = (max_events as usize).min(EVENT_RESPONSE_MAX);
                match self.bridge.read_events(
                    &mut crate::zds::ZDS,
                    session.client_id,
                    session.app_id,
                    session.process_generation,
                    &mut events[..capacity],
                ) {
                    Ok(count) => {
                        if let Some(client) = self.clients.get_mut(index) {
                            Self::queue_event_response(client, request_id, STATUS_OK, &events[..count]);
                        }
                        return;
                    }
                    Err(error) => status = Self::bridge_status(error),
                }
            },
        }

        if let Some(client) = self.clients.get_mut(index) {
            if let Some(handle) = returned_handle {
                Self::queue_response_with_handle(client, request_id, status, handle);
            } else {
                Self::queue_response(client, request_id, status);
            }
        }
    }

    unsafe fn poll_client(&mut self, index: usize) {
        let mut disconnect = false;
        let mut pending_request: Option<(ZdsClientSession, crate::zds::protocol::ZdsDecodedRequest)> = None;
        {
            let client = &mut self.clients[index];
            if client.fd < 0 { return; }

            if client.tx_offset < client.tx_len {
                let remaining = client.tx_len - client.tx_offset;
                let written = sys::write(
                    client.fd,
                    client.tx[client.tx_offset..].as_ptr(),
                    remaining,
                );
                if written > 0 {
                    client.tx_offset += (written as usize).min(remaining);
                } else if written != EAGAIN && written != EINTR && written != 0 {
                    disconnect = true;
                }
                if client.tx_offset >= client.tx_len {
                    client.tx_len = 0;
                    client.tx_offset = 0;
                }
            }

            if !disconnect && client.tx_len == 0 && client.rx_len < client.rx.len() {
                let remaining = client.rx.len() - client.rx_len;
                let received = sys::read(
                    client.fd,
                    client.rx[client.rx_len..].as_mut_ptr(),
                    remaining,
                );
                if received == 0 {
                    disconnect = true;
                } else if received > 0 {
                    client.rx_len += received as usize;
                } else if received != EAGAIN && received != EINTR {
                    disconnect = true;
                }
            }

            if !disconnect && client.tx_len == 0 && client.rx_len >= crate::zds::protocol::ZDS_HEADER_LEN {
                let frame_len = u32::from_le_bytes([
                    client.rx[8], client.rx[9], client.rx[10], client.rx[11],
                ]) as usize;
                if frame_len < crate::zds::protocol::ZDS_HEADER_LEN
                    || frame_len > crate::zds::protocol::ZDS_MAX_MESSAGE_LEN
                {
                    self.protocol_errors = self.protocol_errors.saturating_add(1);
                    disconnect = true;
                } else if client.rx_len >= frame_len {
                    match crate::zds::protocol::decode_request_frame(&client.rx[..frame_len]) {
                        Ok(message) => {
                            if message.request == crate::zds::protocol::ZdsRequest::Hello
                                && !client.hello_complete
                            {
                                client.hello_complete = true;
                                Self::queue_response(client, message.header.request_id, STATUS_OK);
                            } else if client.hello_complete {
                                pending_request = Some((client.session, message));
                            } else {
                                Self::queue_response(client, message.header.request_id, STATUS_PROTOCOL_ERROR);
                            }
                        }
                        Err(_) => {
                            self.protocol_errors = self.protocol_errors.saturating_add(1);
                            disconnect = true;
                        }
                    }
                    let remaining = client.rx_len - frame_len;
                    client.rx.copy_within(frame_len..client.rx_len, 0);
                    client.rx_len = remaining;
                }
            }
        }
        #[cfg(not(test))]
        if let Some((session, message)) = pending_request {
            self.dispatch_request(index, session, message);
        }
        #[cfg(test)]
        let _ = pending_request;
        if disconnect { self.disconnect(index); }
    }

    /// Accept authenticated local clients and dispatch lease-backed surface
    /// operations and bounded per-client event reads without blocking the WM.
    pub unsafe fn poll(&mut self, registry: &ProcessRegistry) {
        self.accept_ready(registry);
        let mut index = 0usize;
        while index < MAX_ZDS_IPC_CLIENTS {
            self.poll_client(index);
            index += 1;
        }
    }
}

pub static mut SERVER: ZdsIpcServer = ZdsIpcServer::new();

#[cfg(test)]
mod transport_tests {
    use super::*;

    #[test]
    fn poll_descriptors_include_listener_and_client_readiness() {
        let mut server = ZdsIpcServer::new();
        server.listener_fd = 9;
        server.clients[0] = ZdsIpcClient { fd: 11, ..ZdsIpcClient::EMPTY };
        server.clients[1] = ZdsIpcClient { fd: 12, tx_len: 22, tx_offset: 0, ..ZdsIpcClient::EMPTY };
        let mut descriptors = [crate::sys::PollFd { fd: -1, events: 0, revents: 0 }; 8];
        let count = server.append_poll_descriptors(&mut descriptors);
        assert_eq!(count, 3);
        assert_eq!((descriptors[0].fd, descriptors[0].events), (9, 1));
        assert_eq!((descriptors[1].fd, descriptors[1].events), (11, 1));
        assert_eq!((descriptors[2].fd, descriptors[2].events), (12, 4));
    }

    #[test]
    fn hello_response_uses_bounded_v1_response_frame() {
        let mut client = ZdsIpcClient::EMPTY;
        ZdsIpcServer::queue_response(&mut client, 0x1234_5678, STATUS_OK);
        assert_eq!(client.tx_len, RESPONSE_LEN);
        let header = crate::zds::protocol::decode_header(&client.tx[..client.tx_len]).unwrap();
        assert_eq!(header.opcode, crate::zds::protocol::ZdsOpcode::Response);
        assert_eq!(header.request_id, 0x1234_5678);
        assert_eq!(header.message_len as usize, RESPONSE_LEN);
        assert_eq!(u16::from_le_bytes([client.tx[20], client.tx[21]]), STATUS_OK);
    }

    #[test]
    fn create_response_returns_server_generated_surface_handle() {
        let mut client = ZdsIpcClient::EMPTY;
        ZdsIpcServer::queue_response_with_handle(&mut client, 55, STATUS_OK, 0x1234_5678);
        assert_eq!(client.tx_len, RESPONSE_HANDLE_LEN);
        let header = crate::zds::protocol::decode_header(&client.tx[..client.tx_len]).unwrap();
        assert_eq!(header.opcode, crate::zds::protocol::ZdsOpcode::Response);
        assert_eq!(header.request_id, 55);
        assert_eq!(u16::from_le_bytes([client.tx[20], client.tx[21]]), STATUS_OK);
        assert_eq!(u32::from_le_bytes([client.tx[22], client.tx[23], client.tx[24], client.tx[25]]), 0x1234_5678);
    }

    #[test]
    fn disconnect_retires_authenticated_session_and_closes_slot() {
        let mut server = ZdsIpcServer::new();
        let peer = ZdsAuthenticatedPeer {
            pid: 42, uid: 0, gid: 0, app_id: 3, generation: 9, client_id: 9,
        };
        let session = server.sessions.register(peer).unwrap();
        server.clients[0] = ZdsIpcClient { fd: 7, session, ..ZdsIpcClient::EMPTY };
        assert_eq!(server.active_clients(), 1);
        server.disconnect(0);
        assert_eq!(server.active_clients(), 0);
        assert_eq!(server.clients[0].fd, -1);
        assert_eq!(server.sessions.lookup_client(9), None);
    }

    fn socket_pair() -> [isize; 2] {
        let mut sockets = [-1i32; 2];
        let result = unsafe {
            crate::sys::socketpair(AF_UNIX, SOCK_STREAM | SOCK_NONBLOCK, 0, sockets.as_mut_ptr())
        };
        assert_eq!(result, 0, "host socketpair must succeed");
        [sockets[0] as isize, sockets[1] as isize]
    }

    fn hello_frame(request_id: u32) -> [u8; crate::zds::protocol::ZDS_HEADER_LEN] {
        let mut frame = [0u8; crate::zds::protocol::ZDS_HEADER_LEN];
        frame[0..4].copy_from_slice(b"ZDS1");
        frame[4..6].copy_from_slice(&1u16.to_le_bytes());
        frame[6..8].copy_from_slice(&(crate::zds::protocol::ZdsOpcode::Hello as u16).to_le_bytes());
        frame[8..12].copy_from_slice(&(crate::zds::protocol::ZDS_HEADER_LEN as u32).to_le_bytes());
        frame[12..16].copy_from_slice(&request_id.to_le_bytes());
        frame
    }

    fn register_test_client(server: &mut ZdsIpcServer, index: usize, fd: isize, pid: i32, generation: u32) {
        let peer = ZdsAuthenticatedPeer {
            pid, uid: 0, gid: 0, app_id: generation as u16,
            generation, client_id: generation,
        };
        let session = server.sessions.register(peer).unwrap();
        server.clients[index] = ZdsIpcClient { fd, session, ..ZdsIpcClient::EMPTY };
    }

    fn read_response(fd: isize) -> [u8; RESPONSE_LEN] {
        let mut response = [0u8; RESPONSE_LEN];
        let received = unsafe { crate::sys::read(fd, response.as_mut_ptr(), response.len()) };
        assert_eq!(received, RESPONSE_LEN as isize);
        response
    }

    #[test]
    fn fragmented_hello_is_buffered_until_a_complete_frame_arrives() {
        let sockets = socket_pair();
        let mut server = ZdsIpcServer::new();
        register_test_client(&mut server, 0, sockets[0], 42, 9);
        let frame = hello_frame(0x1122_3344);

        let first = unsafe { crate::sys::write(sockets[1], frame.as_ptr(), 7) };
        assert_eq!(first, 7);
        unsafe { server.poll_client(0); }
        assert_eq!(server.clients[0].rx_len, 7);
        assert!(!server.clients[0].hello_complete);
        assert_eq!(server.clients[0].tx_len, 0);

        let rest = unsafe { crate::sys::write(sockets[1], frame[7..].as_ptr(), frame.len() - 7) };
        assert_eq!(rest, (frame.len() - 7) as isize);
        unsafe { server.poll_client(0); }
        assert!(server.clients[0].hello_complete);
        assert_eq!(server.clients[0].tx_len, RESPONSE_LEN);
        unsafe { server.poll_client(0); }

        let response = read_response(sockets[1]);
        let header = crate::zds::protocol::decode_header(&response).unwrap();
        assert_eq!(header.request_id, 0x1122_3344);
        assert_eq!(u16::from_le_bytes([response[20], response[21]]), STATUS_OK);
        assert_eq!(server.active_clients(), 1);

        unsafe {
            let _ = crate::sys::close(sockets[1]);
            server.poll_client(0);
        }
        assert_eq!(server.active_clients(), 0);
    }

    #[test]
    fn independent_clients_complete_handshakes_and_disconnect_independently() {
        let first = socket_pair();
        let second = socket_pair();
        let mut server = ZdsIpcServer::new();
        register_test_client(&mut server, 0, first[0], 41, 11);
        register_test_client(&mut server, 1, second[0], 42, 22);
        let first_frame = hello_frame(101);
        let second_frame = hello_frame(202);

        assert_eq!(unsafe { crate::sys::write(first[1], first_frame.as_ptr(), first_frame.len()) }, first_frame.len() as isize);
        assert_eq!(unsafe { crate::sys::write(second[1], second_frame.as_ptr(), second_frame.len()) }, second_frame.len() as isize);
        unsafe {
            server.poll_client(0);
            server.poll_client(1);
            server.poll_client(0);
            server.poll_client(1);
        }

        let first_response = read_response(first[1]);
        let second_response = read_response(second[1]);
        assert_eq!(crate::zds::protocol::decode_header(&first_response).unwrap().request_id, 101);
        assert_eq!(crate::zds::protocol::decode_header(&second_response).unwrap().request_id, 202);
        assert_eq!(server.active_clients(), 2);

        unsafe {
            let _ = crate::sys::close(first[1]);
            server.poll_client(0);
        }
        assert_eq!(server.active_clients(), 1);
        assert_eq!(server.sessions.lookup_client(11), None);
        assert!(server.sessions.lookup_client(22).is_some());
        assert_eq!(server.clients[1].fd, second[0]);

        unsafe {
            let _ = crate::sys::close(second[1]);
            server.poll_client(1);
        }
        assert_eq!(server.active_clients(), 0);
    }

    #[test]
    fn process_exit_revokes_only_the_exact_generation_even_if_socket_is_open() {
        let first = socket_pair();
        let second = socket_pair();
        let mut server = ZdsIpcServer::new();
        register_test_client(&mut server, 0, first[0], 61, 41);
        register_test_client(&mut server, 1, second[0], 62, 42);

        server.process_exited(61, 41);
        assert_eq!(server.active_clients(), 1);
        assert_eq!(server.sessions.lookup_client(41), None);
        assert!(server.sessions.lookup_client(42).is_some());
        let mut eof_probe = [0u8; 1];
        assert_eq!(unsafe { crate::sys::read(first[1], eof_probe.as_mut_ptr(), eof_probe.len()) }, 0);

        // PID reuse with a new generation must not be affected by an old exit.
        let replacement = socket_pair();
        register_test_client(&mut server, 0, replacement[0], 61, 43);
        server.process_exited(61, 41);
        assert_eq!(server.active_clients(), 2);
        assert!(server.sessions.lookup_client(43).is_some());

        unsafe {
            let _ = crate::sys::close(first[1]);
            let _ = crate::sys::close(second[1]);
            let _ = crate::sys::close(replacement[1]);
            server.disconnect(0);
            server.disconnect(1);
        }
        assert_eq!(server.active_clients(), 0);
    }

    #[test]
    fn malformed_frame_closes_only_the_offending_client() {
        let bad = socket_pair();
        let good = socket_pair();
        let mut server = ZdsIpcServer::new();
        register_test_client(&mut server, 0, bad[0], 51, 31);
        register_test_client(&mut server, 1, good[0], 52, 32);
        let mut malformed = hello_frame(303);
        malformed[0] = b'X';
        assert_eq!(unsafe { crate::sys::write(bad[1], malformed.as_ptr(), malformed.len()) }, malformed.len() as isize);

        unsafe { server.poll_client(0); }
        assert_eq!(server.protocol_errors(), 1);
        assert_eq!(server.active_clients(), 1);
        assert_eq!(server.sessions.lookup_client(31), None);
        assert!(server.sessions.lookup_client(32).is_some());

        unsafe {
            let _ = crate::sys::close(bad[1]);
            let _ = crate::sys::close(good[1]);
            server.poll_client(1);
        }
        assert_eq!(server.active_clients(), 0);
    }

}
