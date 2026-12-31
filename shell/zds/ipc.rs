//! Kernel-authenticated ZDS peer identity helpers.
//!
//! These helpers deliberately do not create or expose a socket endpoint. They
//! establish the SO_PEERCRED-to-managed-child trust boundary that a future server
//! must call immediately after accept4 and before decoding any client request.

use crate::process::ProcessRegistry;
use crate::sys;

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
