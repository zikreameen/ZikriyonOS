mod sys {
    pub unsafe fn fork() -> isize { -1 }
    pub unsafe fn execve(_: *const u8, _: *const *const u8, _: *const *const u8) -> isize { -1 }
    pub unsafe fn exit_group(_: i32) -> ! { panic!("unexpected exit_group in host test") }
    pub unsafe fn wait4(_: isize, _: *mut i32, _: i32) -> isize { 0 }
    pub unsafe fn kill(_: isize, _: i32) -> isize { 0 }
    pub unsafe fn close_range(_: u32, _: u32, _: u32) -> isize { 0 }
}
#[path = "../shell/process/mod.rs"]
mod process;

#[test]
fn process_launch_validates_static_argv_and_envp_before_fork() {
    static GOOD_PATH: &[u8] = b"/usr/bin/probe\\0";
    static GOOD_ARGV: [&[u8]; 1] = [b"probe\\0"];
    static EMPTY_ARGV: [&[u8]; 0] = [];
    static BAD_ENVP: [&[u8]; 1] = [b"LANG=C"];
    let mut manager = process::ProcessManager::new();
    unsafe {
        assert_eq!(
            manager.spawn(1, b"/bad/path", &GOOD_ARGV, &[]),
            Err(process::ProcessError::InvalidExecutable)
        );
        assert_eq!(
            manager.spawn(1, GOOD_PATH, &EMPTY_ARGV, &[]),
            Err(process::ProcessError::InvalidArgumentVector)
        );
        assert_eq!(
            manager.spawn(1, GOOD_PATH, &GOOD_ARGV, &BAD_ENVP),
            Err(process::ProcessError::InvalidEnvironmentVector)
        );
        assert_eq!(
            manager.spawn(1, GOOD_PATH, &GOOD_ARGV, &[]),
            Err(process::ProcessError::ForkFailed(-1))
        );
    }
}
