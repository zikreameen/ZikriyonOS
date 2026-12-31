#![no_std]
#![no_main]
use core::arch::asm;
use core::panic::PanicInfo;
const SYS_READ: usize = 0;
const SYS_WRITE: usize = 1;
const SYS_CLOSE: usize = 3;
const SYS_SOCKET: usize = 41;
const SYS_CONNECT: usize = 42;
const SYS_EXIT_GROUP: usize = 231;
const AF_UNIX: usize = 1;
const SOCK_STREAM: usize = 1;
#[repr(C)]
struct SockAddrUn { family: u16, path: [u8; 108] }
#[inline(always)]
unsafe fn syscall3(number: usize, a1: usize, a2: usize, a3: usize) -> isize {
    let result: isize;
    asm!("syscall", inlateout("rax") number as isize => result, in("rdi") a1,
         in("rsi") a2, in("rdx") a3, lateout("rcx") _, lateout("r11") _,
         options(nostack));
    result
}
unsafe fn write_all(fd: isize, bytes: &[u8]) -> bool {
    let mut offset = 0usize;
    while offset < bytes.len() {
        let written = syscall3(SYS_WRITE, fd as usize, bytes[offset..].as_ptr() as usize, bytes.len() - offset);
        if written <= 0 { return false; }
        offset += written as usize;
    }
    true
}
unsafe fn read_exact(fd: isize, bytes: &mut [u8]) -> bool {
    let mut offset = 0usize;
    while offset < bytes.len() {
        let received = syscall3(SYS_READ, fd as usize, bytes[offset..].as_mut_ptr() as usize, bytes.len() - offset);
        if received <= 0 { return false; }
        offset += received as usize;
    }
    true
}
fn exit(code: i32) -> ! {
    unsafe {
        syscall3(SYS_EXIT_GROUP, code as usize, 0, 0);
        loop { asm!("ud2", options(noreturn)); }
    }
}
core::arch::global_asm!(
    ".section .text.start, \\\"ax\\\"",
    ".globl _start",
    "_start:",
    "xor ebp, ebp",
    "and rsp, -16",
    "call zds_probe_main",
    "ud2",
);

#[no_mangle]
pub extern "C" fn zds_probe_main() -> ! {
    unsafe {
        let fd = syscall3(SYS_SOCKET, AF_UNIX, SOCK_STREAM, 0);
        if fd < 0 { exit(10); }
        let mut address = SockAddrUn { family: AF_UNIX as u16, path: [0; 108] };
        let path = b"/tmp/zikriyon-zds.sock\0";
        address.path[..path.len()].copy_from_slice(path);
        let address_len = core::mem::size_of::<u16>() + path.len();
        let connected = syscall3(SYS_CONNECT, fd as usize, &address as *const SockAddrUn as usize, address_len);
        if connected < 0 { syscall3(SYS_CLOSE, fd as usize, 0, 0); exit(11); }
        let mut request = [0u8; 20];
        request[0..4].copy_from_slice(b"ZDS1");
        request[4..6].copy_from_slice(&1u16.to_le_bytes());
        request[6..8].copy_from_slice(&1u16.to_le_bytes());
        request[8..12].copy_from_slice(&20u32.to_le_bytes());
        request[12..16].copy_from_slice(&1u32.to_le_bytes());
        request[16..20].copy_from_slice(&0u32.to_le_bytes());
        if !write_all(fd, &request) { syscall3(SYS_CLOSE, fd as usize, 0, 0); exit(12); }
        let mut response = [0u8; 22];
        if !read_exact(fd, &mut response) { syscall3(SYS_CLOSE, fd as usize, 0, 0); exit(13); }
        syscall3(SYS_CLOSE, fd as usize, 0, 0);
        let ok = &response[0..4] == b"ZDS1"
            && u16::from_le_bytes([response[4], response[5]]) == 1
            && u16::from_le_bytes([response[6], response[7]]) == 0x8000
            && u32::from_le_bytes([response[8], response[9], response[10], response[11]]) == 22
            && u32::from_le_bytes([response[12], response[13], response[14], response[15]]) == 1
            && u16::from_le_bytes([response[20], response[21]]) == 0;
        if ok { let _ = write_all(1, b"ZDS probe: authenticated HELLO accepted\n"); exit(0); }
        exit(14);
    }
}
#[panic_handler]
fn panic(_: &PanicInfo) -> ! { exit(127) }
