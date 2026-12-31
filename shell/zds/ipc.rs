//! Kernel-authenticated ZDS peer identity helpers.
//!
//! These helpers deliberately do not create or expose a socket endpoint. They
//! establish the SO_PEERCRED-to-managed-child trust boundary that a future server
//! must call immediately after accept4 and before decoding any client request.

use crate::process::ProcessRegistry;
use crate::sys;
use crate::zds::capability::{ZdsCapabilityRegistry, ZdsSurfaceGrant};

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
const STATUS_OK: u16 = 0;
const STATUS_UNSUPPORTED: u16 = 1;
const STATUS_PROTOCOL_ERROR: u16 = 2;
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
    Listen(isize),
}

pub struct ZdsIpcServer {
    listener_fd: isize,
    sessions: ZdsClientRegistry,
    capabilities: ZdsCapabilityRegistry,
    clients: [ZdsIpcClient; MAX_ZDS_IPC_CLIENTS],
    rejected_peers: u32,
    protocol_errors: u32,
}

impl ZdsIpcServer {
    pub const fn new() -> Self {
        Self {
            listener_fd: -1,
            sessions: ZdsClientRegistry::new(),
            capabilities: ZdsCapabilityRegistry::new(),
            clients: [ZdsIpcClient::EMPTY; MAX_ZDS_IPC_CLIENTS],
            rejected_peers: 0,
            protocol_errors: 0,
        }
    }

    pub const fn active_clients(&self) -> usize { self.sessions.len() }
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
        let _ = sys::chmod(SOCKET_PATH.as_ptr(), 0o600);
        let listening = sys::listen(fd, MAX_ZDS_IPC_CLIENTS as i32);
        if listening < 0 {
            let _ = sys::close(fd);
            let _ = sys::unlink(SOCKET_PATH.as_ptr());
            return Err(ZdsIpcServerError::Listen(listening));
        }
        self.listener_fd = fd;
        Ok(())
    }

    fn disconnect(&mut self, index: usize) {
        if index >= MAX_ZDS_IPC_CLIENTS { return; }
        let client = self.clients[index];
        if client.fd >= 0 {
            unsafe { let _ = sys::close(client.fd); }
            let mut retired = [ZdsSurfaceGrant::EMPTY; crate::zds::MAX_ZDS_SURFACES];
            let count = self.capabilities.take_client_grants(
                client.session.client_id,
                client.session.process_generation,
                &mut retired,
            );
            // A disconnected process must lose both its logical surface and
            // the corresponding ZDM-owned buffer visibility before its slot
            // can be reused by another authenticated process generation.
            #[cfg(not(test))]
            unsafe {
                let mut i = 0usize;
                while i < count {
                    let grant = retired[i];
                    let _ = crate::zds::ZDS.unregister_surface(grant.surface_id);
                    // Revoke only the exact slot lease captured when this
                    // capability was issued. A stale grant must never clear a
                    // slot that has since been reassigned to another process.
                    let lease = crate::zdm::ZdmAppSlotLease {
                        client_id: grant.client_id,
                        process_generation: grant.process_generation,
                        slot: grant.wm_slot,
                        generation: grant.slot_generation,
                    };
                    let _ = crate::zdm::ZDM.release_app_slot(lease);
                    i += 1;
                }
                let _ = crate::zds::ZDS.discard_client_events(client.session.client_id);
            }
            #[cfg(test)]
            let _ = (&retired, count);
            let _ = self.sessions.remove(client.session.client_id);
        }
        self.clients[index] = ZdsIpcClient::EMPTY;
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

    unsafe fn poll_client(&mut self, index: usize) {
        let mut disconnect = false;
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
                    let decoded = crate::zds::protocol::decode_request_frame(&client.rx[..frame_len]);
                    match decoded {
                        Ok(message) => {
                            let status = if message.request == crate::zds::protocol::ZdsRequest::Hello
                                && !client.hello_complete
                            {
                                client.hello_complete = true;
                                STATUS_OK
                            } else if client.hello_complete {
                                STATUS_UNSUPPORTED
                            } else {
                                STATUS_PROTOCOL_ERROR
                            };
                            Self::queue_response(client, message.header.request_id, status);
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
        if disconnect { self.disconnect(index); }
    }

    /// Accept and service authenticated local clients without blocking the WM.
    /// This initial transport milestone supports HELLO negotiation only; surface
    /// and event dispatch remain disabled until the ZDM shared-surface bridge lands.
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
}
