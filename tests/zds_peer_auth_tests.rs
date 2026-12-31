mod sys {
    pub unsafe fn fork() -> isize { -1 }
    pub unsafe fn execve(_: *const u8, _: *const *const u8, _: *const *const u8) -> isize { -1 }
    pub unsafe fn exit_group(_: i32) -> ! { panic!("unexpected exit_group in host test") }
    pub unsafe fn wait4(_: isize, _: *mut i32, _: i32) -> isize { 0 }
    pub unsafe fn kill(_: isize, _: i32) -> isize { 0 }
    pub unsafe fn close_range(_: u32, _: u32, _: u32) -> isize { 0 }
    pub unsafe fn getsockopt(_: isize, _: i32, _: i32, _: *mut u8, _: *mut u32) -> isize { -95 }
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
