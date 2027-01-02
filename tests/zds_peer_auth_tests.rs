#[path = "../shell/zds/protocol.rs"]
pub mod protocol;
pub const MAX_ZDS_WM_SURFACES: usize = 7;
pub const MAX_ZDS_SURFACES: usize = 14;
#[path = "../shell/zds/capability.rs"]
pub mod capability;
mod zds {
    pub use crate::capability;
    pub use crate::protocol;
    pub const MAX_ZDS_SURFACES: usize = crate::MAX_ZDS_SURFACES;
}
mod sys {
    use core::ffi::{c_int, c_void};
    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
    #[repr(C)]
    pub struct PollFd { pub fd: i32, pub events: i16, pub revents: i16 }
    extern "C" {
        #[link_name = "read"]
        fn host_read(fd: c_int, buffer: *mut c_void, count: usize) -> isize;
        #[link_name = "write"]
        fn host_write(fd: c_int, buffer: *const c_void, count: usize) -> isize;
        #[link_name = "__errno_location"]
        fn host_errno_location() -> *mut c_int;
        #[link_name = "close"]
        fn host_close(fd: c_int) -> c_int;
        #[link_name = "socketpair"]
        fn host_socketpair(domain: c_int, kind: c_int, protocol: c_int, sockets: *mut c_int) -> c_int;
    }
    pub unsafe fn socketpair(domain: i32, kind: i32, protocol: i32, sockets: *mut i32) -> i32 {
        host_socketpair(domain, kind, protocol, sockets)
    }
    pub unsafe fn fork() -> isize { -1 }
    pub unsafe fn execve(_: *const u8, _: *const *const u8, _: *const *const u8) -> isize { -1 }
    pub unsafe fn exit_group(_: i32) -> ! { panic!("unexpected exit_group in host test") }
    pub unsafe fn wait4(_: isize, _: *mut i32, _: i32) -> isize { 0 }
    pub unsafe fn kill(_: isize, _: i32) -> isize { 0 }
    pub unsafe fn close_range(_: u32, _: u32, _: u32) -> isize { 0 }
    pub unsafe fn getsockopt(_: isize, _: i32, _: i32, _: *mut u8, _: *mut u32) -> isize { -95 }
    pub unsafe fn unlink(_: *const u8) -> isize { 0 }
    pub unsafe fn socket(_: i32, _: i32, _: i32) -> isize { -1 }
    pub unsafe fn bind(_: isize, _: *const u8, _: usize) -> isize { -1 }
    pub unsafe fn chmod(_: *const u8, _: usize) -> isize { 0 }
    pub unsafe fn listen(_: isize, _: i32) -> isize { -1 }
    pub unsafe fn close(fd: isize) -> isize { host_close(fd as c_int) as isize }
    pub unsafe fn accept4(_: isize, _: *mut u8, _: *mut u32, _: i32) -> isize { -11 }
    pub unsafe fn write(fd: isize, buffer: *const u8, count: usize) -> isize {
        let result = host_write(fd as c_int, buffer.cast::<c_void>(), count);
        if result == -1 { -(*host_errno_location() as isize) } else { result }
    }
    pub unsafe fn read(fd: isize, buffer: *mut u8, count: usize) -> isize {
        let result = host_read(fd as c_int, buffer.cast::<c_void>(), count);
        if result == -1 { -(*host_errno_location() as isize) } else { result }
    }
}
#[path = "../shell/process/mod.rs"]
mod process;
#[path = "../shell/zds/ipc.rs"]
mod ipc;

#[test]
fn accepts_only_root_owned_pid1_managed_children() {
    let mut registry = process::ProcessRegistry::new();
    let record = registry.register(42, 7).unwrap();
    let peer = ipc::authenticate_peer(
        ipc::ZdsPeerCredentials { pid: 42, uid: 0, gid: 0 },
        &registry,
    ).unwrap();
    assert_eq!(peer.pid, 42);
    assert_eq!(peer.app_id, 7);
    assert_eq!(peer.generation, record.generation);
    assert_eq!(peer.client_id, record.generation);
}

#[test]
fn rejects_unmanaged_pid_and_non_root_credentials() {
    let mut registry = process::ProcessRegistry::new();
    registry.register(42, 7).unwrap();
    assert_eq!(
        ipc::authenticate_peer(
            ipc::ZdsPeerCredentials { pid: 43, uid: 0, gid: 0 },
            &registry,
        ),
        Err(ipc::ZdsPeerAuthError::UnmanagedProcess)
    );
    assert_eq!(
        ipc::authenticate_peer(
            ipc::ZdsPeerCredentials { pid: 42, uid: 1000, gid: 0 },
            &registry,
        ),
        Err(ipc::ZdsPeerAuthError::UntrustedCredentials)
    );
    assert_eq!(
        ipc::authenticate_peer(
            ipc::ZdsPeerCredentials { pid: 1, uid: 0, gid: 0 },
            &registry,
        ),
        Err(ipc::ZdsPeerAuthError::UntrustedCredentials)
    );
}

#[test]
fn socket_credential_reader_rejects_invalid_fd_and_reports_kernel_failure() {
    let registry = process::ProcessRegistry::new();
    assert_eq!(
        unsafe { ipc::authenticate_socket(-1, &registry) },
        Err(ipc::ZdsPeerAuthError::InvalidSocket)
    );
    assert_eq!(
        unsafe { ipc::authenticate_socket(4, &registry) },
        Err(ipc::ZdsPeerAuthError::CredentialReadFailed(-95))
    );
}

#[test]
fn authenticated_client_sessions_are_bounded_and_generation_checked() {
    let mut sessions = ipc::ZdsClientRegistry::new();
    let peer = ipc::ZdsAuthenticatedPeer {
        pid: 42, uid: 0, gid: 0, app_id: 7, generation: 11, client_id: 11,
    };
    let session = sessions.register(peer).unwrap();
    assert_eq!(session.pid, 42);
    assert_eq!(sessions.lookup_client(11), Some(session));
    assert_eq!(sessions.lookup_pid(42), Some(session));
    assert!(sessions.is_authorized(11, 11));
    assert!(!sessions.is_authorized(11, 12));
    assert!(sessions.register(peer).is_none());
    assert_eq!(sessions.remove(11), Some(session));
    assert_eq!(sessions.lookup_client(11), None);
    assert_eq!(sessions.len(), 0);
}

#[test]
fn authenticated_client_sessions_enforce_fixed_capacity() {
    let mut sessions = ipc::ZdsClientRegistry::new();
    for index in 0..ipc::MAX_ZDS_IPC_CLIENTS {
        let pid = 100 + index as i32;
        let generation = index as u32 + 1;
        assert!(sessions.register(ipc::ZdsAuthenticatedPeer {
            pid, uid: 0, gid: 0, app_id: index as u16 + 1,
            generation, client_id: generation,
        }).is_some());
    }
    assert!(sessions.is_full());
    assert!(sessions.register(ipc::ZdsAuthenticatedPeer {
        pid: 999, uid: 0, gid: 0, app_id: 99, generation: 99, client_id: 99,
    }).is_none());
}

#[test]
fn reserved_input_service_identity_cannot_authenticate_as_an_app_client() {
    let mut registry = process::ProcessRegistry::new();
    registry.register(77, process::PROCESS_APP_ID_INPUT_SERVICE).unwrap();
    assert_eq!(
        ipc::authenticate_peer(
            ipc::ZdsPeerCredentials { pid: 77, uid: 0, gid: 0 },
            &registry,
        ),
        Err(ipc::ZdsPeerAuthError::WrongProcessRole)
    );
}

#[test]
fn dedicated_input_service_authenticator_accepts_only_reserved_managed_role() {
    let mut registry = process::ProcessRegistry::new();
    let record = registry.register(77, process::PROCESS_APP_ID_INPUT_SERVICE).unwrap();
    let peer = ipc::authenticate_input_service_peer(
        ipc::ZdsPeerCredentials { pid: 77, uid: 0, gid: 0 },
        &registry,
    ).unwrap();
    assert_eq!(peer.pid, 77);
    assert_eq!(peer.app_id, process::PROCESS_APP_ID_INPUT_SERVICE);
    assert_eq!(peer.generation, record.generation);

    assert_eq!(
        ipc::authenticate_input_service_peer(
            ipc::ZdsPeerCredentials { pid: 78, uid: 0, gid: 0 },
            &registry,
        ),
        Err(ipc::ZdsPeerAuthError::UnmanagedProcess)
    );
    assert_eq!(
        ipc::authenticate_input_service_peer(
            ipc::ZdsPeerCredentials { pid: 77, uid: 1000, gid: 0 },
            &registry,
        ),
        Err(ipc::ZdsPeerAuthError::UntrustedCredentials)
    );

    registry.register(79, 7).unwrap();
    assert_eq!(
        ipc::authenticate_input_service_peer(
            ipc::ZdsPeerCredentials { pid: 79, uid: 0, gid: 0 },
            &registry,
        ),
        Err(ipc::ZdsPeerAuthError::WrongProcessRole)
    );
}
