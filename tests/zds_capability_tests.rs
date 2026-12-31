#[path = "../core/compositor/mod.rs"]
mod compositor;
mod sys {
    static mut TEST_BUFFER: [u8; 65_536] = [0; 65_536];
    pub unsafe fn mmap(_: usize, len: usize, _: usize, _: usize, _: isize, _: usize) -> isize {
        if len > 65_536 { return -12; }
        core::ptr::addr_of_mut!(TEST_BUFFER).cast::<u8>() as isize
    }
    pub unsafe fn munmap(_: *mut u8, _: usize) -> isize { 0 }
    pub const O_RDONLY: usize = 0;
    pub const O_WRONLY: usize = 1;
    pub const O_NONBLOCK: usize = 0x800;
    pub unsafe fn openat(_: *const u8, _: usize, _: usize) -> isize { -1 }
    pub unsafe fn close(_: isize) -> isize { 0 }
    pub unsafe fn read(_: isize, _: *mut u8, _: usize) -> isize { -1 }
    pub unsafe fn write(_: isize, _: *const u8, _: usize) -> isize { -1 }
    pub unsafe fn ioctl(_: isize, _: usize, _: usize) -> isize { -1 }
    pub unsafe fn mono_ms() -> u64 { 0 }
    pub unsafe fn sleep_ms(_: u64) {}
}
#[path = "../shell/zdm/mod.rs"]
mod zdm;
#[path = "../shell/zds/mod.rs"]
mod zds;

use zds::capability::{
    ZdsCapabilityError, ZdsCapabilityRegistry, ZdsOperation,
    CAP_EVENT_READ, CAP_SURFACE_CREATE, CAP_SURFACE_DESTROY, CAP_SURFACE_UPDATE,
};

fn registry() -> ZdsCapabilityRegistry {
    ZdsCapabilityRegistry::new()
}

#[test]
fn grant_binds_surface_to_authenticated_process_generation() {
    let mut caps = registry();
    let grant = caps.grant(10, 7, 44, 1001, 9, 1, CAP_SURFACE_UPDATE | CAP_EVENT_READ).unwrap();
    assert_eq!(grant.wm_slot, 9);
    assert_eq!(grant.slot_generation, 1);
    assert!(caps.authorize(10, 7, 44, 1001, grant.generation, ZdsOperation::Update).is_ok());
    assert!(caps.authorize(10, 7, 44, 1001, grant.generation, ZdsOperation::ReadEvents).is_ok());
}

#[test]
fn another_client_cannot_update_or_destroy_a_surface() {
    let mut caps = registry();
    let grant = caps.grant(10, 7, 44, 1001, 9, 1, CAP_SURFACE_UPDATE | CAP_SURFACE_DESTROY).unwrap();
    assert_eq!(
        caps.authorize(11, 7, 44, 1001, grant.generation, ZdsOperation::Update),
        Err(ZdsCapabilityError::NotOwner)
    );
    assert_eq!(
        caps.authorize(10, 7, 44, 1001, grant.generation, ZdsOperation::Destroy),
        Ok(grant)
    );
}

#[test]
fn stale_process_or_surface_generation_is_rejected() {
    let mut caps = registry();
    let grant = caps.grant(10, 7, 44, 1001, 9, 1, CAP_SURFACE_UPDATE).unwrap();
    assert_eq!(
        caps.authorize(10, 7, 45, 1001, grant.generation, ZdsOperation::Update),
        Err(ZdsCapabilityError::NotOwner)
    );
    assert_eq!(
        caps.authorize(10, 7, 44, 1001, grant.generation.wrapping_add(1), ZdsOperation::Update),
        Err(ZdsCapabilityError::NotOwner)
    );
}

#[test]
fn capabilities_are_least_privilege_and_unknown_bits_are_rejected() {
    let mut caps = registry();
    let grant = caps.grant(10, 7, 44, 1001, 9, 1, CAP_SURFACE_UPDATE).unwrap();
    assert_eq!(
        caps.authorize(10, 7, 44, 1001, grant.generation, ZdsOperation::Create),
        Err(ZdsCapabilityError::PermissionDenied)
    );
    assert_eq!(
        caps.grant(10, 7, 44, 1002, 10, 1, CAP_SURFACE_CREATE | (1 << 15)),
        Err(ZdsCapabilityError::InvalidCapabilities)
    );
}

#[test]
fn duplicate_surface_and_wm_slot_are_rejected() {
    let mut caps = registry();
    caps.grant(10, 7, 44, 1001, 9, 1, CAP_SURFACE_CREATE).unwrap();
    assert_eq!(
        caps.grant(11, 8, 55, 1001, 10, 1, CAP_SURFACE_CREATE),
        Err(ZdsCapabilityError::DuplicateSurface)
    );
    assert_eq!(
        caps.grant(11, 8, 55, 1002, 9, 1, CAP_SURFACE_CREATE),
        Err(ZdsCapabilityError::DuplicateSlot)
    );
}

#[test]
fn process_exit_revokes_only_matching_client_generation() {
    let mut caps = registry();
    caps.grant(10, 7, 44, 1001, 8, 1, CAP_SURFACE_UPDATE).unwrap();
    caps.grant(10, 7, 44, 1002, 9, 1, CAP_SURFACE_UPDATE).unwrap();
    caps.grant(10, 7, 45, 1003, 10, 1, CAP_SURFACE_UPDATE).unwrap();
    assert_eq!(caps.revoke_client(10, 44), 2);
    assert_eq!(caps.len(), 1);
    assert!(caps.lookup(1001).is_none());
    assert!(caps.lookup(1002).is_none());
    assert!(caps.lookup(1003).is_some());
}

#[test]
fn revoked_surface_handle_cannot_be_reused_by_old_client() {
    let mut caps = registry();
    let grant = caps.grant(10, 7, 44, 1001, 9, 1, CAP_SURFACE_DESTROY).unwrap();
    assert!(caps.revoke_surface(10, 44, 1001).is_ok());
    assert_eq!(
        caps.authorize(10, 7, 44, 1001, grant.generation, ZdsOperation::Destroy),
        Err(ZdsCapabilityError::NotOwner)
    );
}

#[test]
fn disconnect_take_returns_only_matching_generation_for_runtime_cleanup() {
    let mut caps = registry();
    caps.grant(10, 7, 44, 1001, 8, 1, CAP_SURFACE_DESTROY).unwrap();
    caps.grant(10, 7, 44, 1002, 9, 1, CAP_SURFACE_DESTROY).unwrap();
    caps.grant(10, 7, 45, 1003, 10, 1, CAP_SURFACE_DESTROY).unwrap();

    let mut retired = [zds::capability::ZdsSurfaceGrant::EMPTY; zds::MAX_ZDS_SURFACES];
    let count = caps.take_client_grants(10, 44, &mut retired);

    assert_eq!(count, 2);
    assert_eq!(retired[0].surface_id, 1001);
    assert_eq!(retired[0].slot_generation, 1);
    assert_eq!(retired[1].surface_id, 1002);
    assert!(caps.lookup(1001).is_none());
    assert!(caps.lookup(1002).is_none());
    assert!(caps.lookup(1003).is_some());
    assert_eq!(caps.len(), 1);
}

#[test]
fn generation_wrap_skips_values_still_held_by_live_grants() {
    let mut caps = registry();
    let first = caps.grant(10, 7, 44, 1001, 8, 1, CAP_SURFACE_UPDATE).unwrap();
    caps.next_generation = u32::MAX;
    let second = caps.grant(11, 8, 55, 1002, 9, 1, CAP_SURFACE_UPDATE).unwrap();
    assert_ne!(first.generation, second.generation);
    assert_ne!(second.generation, 0);
}


#[test]
fn capability_registry_accepts_only_app_surface_slots() {
    let mut caps = registry();
    assert_eq!(
        caps.grant(10, 7, 44, 2001, 0, 1, CAP_SURFACE_CREATE),
        Err(ZdsCapabilityError::InvalidSlot)
    );
    for index in 0..zds::MAX_ZDS_SURFACES - zds::MAX_ZDS_WM_SURFACES {
        let slot = zds::MAX_ZDS_WM_SURFACES + index;
        assert!(caps.grant(10 + index as u32, 7, 44, 3000 + index as u32, slot, index as u32 + 1, CAP_SURFACE_CREATE).is_ok());
    }
    assert!(caps.is_full());
}


#[test]
fn zero_slot_generation_is_rejected() {
    let mut caps = registry();
    assert_eq!(
        caps.grant(10, 7, 44, 4001, zds::MAX_ZDS_WM_SURFACES, 0, CAP_SURFACE_CREATE),
        Err(ZdsCapabilityError::InvalidSlot)
    );
}
