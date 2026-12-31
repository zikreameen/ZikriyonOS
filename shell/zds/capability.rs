//! Per-client ZDS capabilities and surface ownership.
//!
//! Grants are created only by the display-server control plane after peer
//! authentication. Apps receive opaque surface IDs, never ZDM slots or pointers.
//! This registry is fixed-capacity and allocation-free for the no_std runtime.

use super::{MAX_ZDS_SURFACES, MAX_ZDS_WM_SURFACES};

const MAX_ZDS_APP_SURFACES: usize = MAX_ZDS_SURFACES - MAX_ZDS_WM_SURFACES;

pub const CAP_SURFACE_CREATE: u16 = 1 << 0;
pub const CAP_SURFACE_UPDATE: u16 = 1 << 1;
pub const CAP_SURFACE_DESTROY: u16 = 1 << 2;
pub const CAP_FOCUS_REQUEST: u16 = 1 << 3;
pub const CAP_EVENT_READ: u16 = 1 << 4;
pub const CAP_ALL: u16 = CAP_SURFACE_CREATE
    | CAP_SURFACE_UPDATE
    | CAP_SURFACE_DESTROY
    | CAP_FOCUS_REQUEST
    | CAP_EVENT_READ;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u16)]
pub enum ZdsOperation {
    Create = CAP_SURFACE_CREATE,
    Update = CAP_SURFACE_UPDATE,
    Destroy = CAP_SURFACE_DESTROY,
    Focus = CAP_FOCUS_REQUEST,
    ReadEvents = CAP_EVENT_READ,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ZdsSurfaceGrant {
    pub client_id: u32,
    pub app_id: u16,
    pub process_generation: u32,
    pub surface_id: u32,
    /// ZDM compositor slot granted by the server, never chosen by the client.
    pub wm_slot: u8,
    /// Exact allocator generation required to retire/reuse this slot safely.
    pub slot_generation: u32,
    pub generation: u32,
    pub capabilities: u16,
}

impl ZdsSurfaceGrant {
    pub const EMPTY: Self = Self {
        client_id: 0,
        app_id: 0,
        process_generation: 0,
        surface_id: 0,
        wm_slot: 0,
        slot_generation: 0,
        generation: 0,
        capabilities: 0,
    };

    pub const fn is_valid(self) -> bool {
        self.client_id != 0
            && self.app_id != 0
            && self.process_generation != 0
            && self.surface_id != 0
            && self.slot_generation != 0
            && self.generation != 0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ZdsCapabilityError {
    InvalidIdentity,
    InvalidSurface,
    InvalidSlot,
    InvalidCapabilities,
    DuplicateSurface,
    DuplicateSlot,
    RegistryFull,
    NotOwner,
    PermissionDenied,
}

/// Owns the security mapping between authenticated processes, opaque surface
/// handles, and compositor slots. Slots are never accepted from app requests.
pub struct ZdsCapabilityRegistry {
    grants: [ZdsSurfaceGrant; MAX_ZDS_APP_SURFACES],
    len: usize,
    pub(crate) next_generation: u32,
}

impl ZdsCapabilityRegistry {
    pub const fn new() -> Self {
        Self {
            grants: [ZdsSurfaceGrant::EMPTY; MAX_ZDS_APP_SURFACES],
            len: 0,
            next_generation: 1,
        }
    }

    pub const fn len(&self) -> usize {
        self.len
    }

    pub const fn is_full(&self) -> bool {
        self.len == MAX_ZDS_APP_SURFACES
    }

    pub fn grant(
        &mut self,
        client_id: u32,
        app_id: u16,
        process_generation: u32,
        surface_id: u32,
        wm_slot: usize,
        slot_generation: u32,
        capabilities: u16,
    ) -> Result<ZdsSurfaceGrant, ZdsCapabilityError> {
        if client_id == 0 || app_id == 0 || process_generation == 0 {
            return Err(ZdsCapabilityError::InvalidIdentity);
        }
        if surface_id == 0 {
            return Err(ZdsCapabilityError::InvalidSurface);
        }
        if wm_slot < super::MAX_ZDS_WM_SURFACES || wm_slot >= MAX_ZDS_SURFACES || slot_generation == 0 {
            return Err(ZdsCapabilityError::InvalidSlot);
        }
        if capabilities == 0 || capabilities & !CAP_ALL != 0 {
            return Err(ZdsCapabilityError::InvalidCapabilities);
        }
        if self.grants.iter().any(|g| g.is_valid() && g.surface_id == surface_id) {
            return Err(ZdsCapabilityError::DuplicateSurface);
        }
        if self.grants.iter().any(|g| g.is_valid() && g.wm_slot as usize == wm_slot) {
            return Err(ZdsCapabilityError::DuplicateSlot);
        }
        let index = self.grants.iter().position(|g| !g.is_valid())
            .ok_or(ZdsCapabilityError::RegistryFull)?;
        // The fixed registry is small; a bounded scan avoids reusing any live
        // generation, including when the counter wraps.
        let mut generation = self.next_generation;
        let mut attempts = 0usize;
        loop {
            generation = generation.wrapping_add(1);
            if generation == 0 {
                generation = 1;
            }
            if !self.grants.iter().any(|grant| grant.is_valid() && grant.generation == generation) {
                break;
            }
            attempts += 1;
            if attempts > MAX_ZDS_APP_SURFACES {
                return Err(ZdsCapabilityError::RegistryFull);
            }
        }
        self.next_generation = generation;
        let grant = ZdsSurfaceGrant {
            client_id,
            app_id,
            process_generation,
            surface_id,
            wm_slot: wm_slot as u8,
            slot_generation,
            generation,
            capabilities,
        };
        self.grants[index] = grant;
        self.len += 1;
        Ok(grant)
    }

    pub fn authorize(
        &self,
        client_id: u32,
        app_id: u16,
        process_generation: u32,
        surface_id: u32,
        grant_generation: u32,
        operation: ZdsOperation,
    ) -> Result<ZdsSurfaceGrant, ZdsCapabilityError> {
        let grant = self.grants.iter().copied()
            .find(|g| g.is_valid() && g.surface_id == surface_id)
            .ok_or(ZdsCapabilityError::NotOwner)?;
        if grant.client_id != client_id
            || grant.app_id != app_id
            || grant.process_generation != process_generation
            || grant.generation != grant_generation
        {
            return Err(ZdsCapabilityError::NotOwner);
        }
        if grant.capabilities & (operation as u16) == 0 {
            return Err(ZdsCapabilityError::PermissionDenied);
        }
        Ok(grant)
    }

    pub fn revoke_surface(
        &mut self,
        client_id: u32,
        process_generation: u32,
        surface_id: u32,
    ) -> Result<ZdsSurfaceGrant, ZdsCapabilityError> {
        let index = self.grants.iter().position(|g| g.is_valid() && g.surface_id == surface_id)
            .ok_or(ZdsCapabilityError::NotOwner)?;
        let grant = self.grants[index];
        if grant.client_id != client_id || grant.process_generation != process_generation {
            return Err(ZdsCapabilityError::NotOwner);
        }
        self.grants[index] = ZdsSurfaceGrant::EMPTY;
        self.len -= 1;
        Ok(grant)
    }

    /// Revoke all surface grants for a process generation and return the
    /// removed records so the caller can retire matching ZDS/ZDM state.
    pub fn take_client_grants(
        &mut self,
        client_id: u32,
        process_generation: u32,
        out: &mut [ZdsSurfaceGrant],
    ) -> usize {
        if client_id == 0 || process_generation == 0 || out.is_empty() {
            return 0;
        }
        let mut removed = 0usize;
        for grant in self.grants.iter_mut() {
            if grant.is_valid()
                && grant.client_id == client_id
                && grant.process_generation == process_generation
                && removed < out.len()
            {
                out[removed] = *grant;
                *grant = ZdsSurfaceGrant::EMPTY;
                removed += 1;
            }
        }
        self.len -= removed;
        removed
    }

    /// Count-only compatibility helper for callers that do not need cleanup data.
    pub fn revoke_client(&mut self, client_id: u32, process_generation: u32) -> usize {
        let mut removed = [ZdsSurfaceGrant::EMPTY; MAX_ZDS_APP_SURFACES];
        self.take_client_grants(client_id, process_generation, &mut removed)
    }

    pub fn lookup(&self, surface_id: u32) -> Option<ZdsSurfaceGrant> {
        self.grants.iter().copied().find(|g| g.is_valid() && g.surface_id == surface_id)
    }

    pub fn has_client_grant(
        &self,
        client_id: u32,
        app_id: u16,
        process_generation: u32,
    ) -> bool {
        self.grants.iter().any(|grant| {
            grant.is_valid()
                && grant.client_id == client_id
                && grant.app_id == app_id
                && grant.process_generation == process_generation
        })
    }

    pub fn client_authorized(
        &self,
        client_id: u32,
        app_id: u16,
        process_generation: u32,
        operation: ZdsOperation,
    ) -> bool {
        client_id != 0
            && app_id != 0
            && process_generation != 0
            && self.grants.iter().any(|grant| {
                grant.is_valid()
                    && grant.client_id == client_id
                    && grant.app_id == app_id
                    && grant.process_generation == process_generation
                    && grant.capabilities & (operation as u16) != 0
            })
    }

}
