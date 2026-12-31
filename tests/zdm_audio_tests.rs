mod sys {
    pub const O_WRONLY: usize = 1;
    pub const O_NONBLOCK: usize = 0x800;
    pub const O_RDONLY: usize = 0;
    pub unsafe fn openat(_: *const u8, _: usize, _: usize) -> isize { -1 }
    pub unsafe fn close(_: isize) -> isize { 0 }
    pub unsafe fn read(_: isize, _: *mut u8, _: usize) -> isize { 0 }
    pub unsafe fn write(_: isize, _: *const u8, _: usize) -> isize { 0 }
    pub unsafe fn ioctl(_: isize, _: usize, _: usize) -> isize { -1 }
    pub unsafe fn mono_ms() -> u64 { 0 }
    pub unsafe fn sleep_ms(_: u64) {}
}
#[path = "../shell/zdm/audio.rs"]
mod audio;
