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
