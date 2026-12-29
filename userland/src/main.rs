//! zik-init — ZikriyonOS PID 1 (no_std, no libc, no BusyBox).
//!
//! Boot sequence:
//!   1. mount /proc, /sys, /dev (devtmpfs) and create /dev/console + /dev/null if missing
//!   2. attach stdin/stdout/stderr to /dev/console
//!   3. set the default hostname to ZIKOS (prompt: zikriyon@ZIKOS:~$)
//!   4. print the ZikriyonOS (Kernel: ZIKOS) welcome banner
//!   5. run the built-in zik-sh shell on the console
//!
//! PID 1 never exits silently: every failure prints an explicit message (to stdout,
//! /dev/console and /dev/ttyS0) with the error code, then halts in a readable loop.

#![no_std]
#![no_main]

mod shell;
mod sys;

use core::panic::PanicInfo;
use shell::*;
use sys::*;

/// Write a diagnostic line to stdout (fd 1), /dev/console and the serial console
/// (/dev/ttyS0), so the reason for a halt stays readable on screen AND in a
/// VirtualBox serial log.
pub fn diag(msg: &str) {
    let b = msg.as_bytes();
    unsafe {
        write(1, b.as_ptr(), b.len());
        for p in [b"/dev/ttyS0\0".as_ptr(), b"/dev/console\0".as_ptr()] {
            let fd = openat(p, O_WRONLY, 0);
            if fd >= 0 {
                write(fd, b.as_ptr(), b.len());
                close(fd);
            }
        }
    }
}

/// diag with a number appended: `prefix<code>\n`
pub fn diag_code(prefix: &str, code: isize) {
    let mut buf = [0u8; 256];
    let mut n = 0usize;
    for &c in prefix.as_bytes() {
        if n < buf.len() - 24 {
            buf[n] = c;
            n += 1;
        }
    }
    let mut v = code;
    if v < 0 {
        if n < buf.len() - 2 {
            buf[n] = b'-';
            n += 1;
        }
        v = -v;
    }
    let mut digits = [0u8; 20];
    let mut d = 0usize;
    if v == 0 {
        digits[0] = b'0';
        d = 1;
    }
    while v > 0 && d < digits.len() {
        digits[d] = b'0' + (v % 10) as u8;
        v /= 10;
        d += 1;
    }
    while d > 0 {
        d -= 1;
        if n < buf.len() - 2 {
            buf[n] = digits[d];
            n += 1;
        }
    }
    buf[n] = b'\n';
    n += 1;
    if let Ok(s) = core::str::from_utf8(&buf[..n]) {
        diag(s);
    }
}

#[panic_handler]
fn panic(_info: &PanicInfo) -> ! {
    diag("\nZikriyonOS: zik-init (PID 1) panicked — halting. See the messages above.\n");
    halt_forever();
}

fn halt_forever() -> ! {
    unsafe {
        sync();
        reboot(RB_HALT_SYSTEM);
    }
    loop {
        unsafe { core::arch::asm!("hlt", options(nomem, nostack)) };
    }
}

/// Mount /dev (devtmpfs), /proc (proc) and /sys (sysfs). Errors are reported, not hidden.
fn mount_all() {
    // make sure the mount points exist (initramfs has them; be safe anyway)
    unsafe {
        for d in [b"/dev\0".as_ptr(), b"/proc\0".as_ptr(), b"/sys\0".as_ptr()] {
            mkdir(d, 0o755); // EEXIST is fine
        }
    }
    let r = unsafe { mount(b"devtmpfs\0".as_ptr(), b"/dev\0".as_ptr(), b"devtmpfs\0".as_ptr(), 0, core::ptr::null()) };
    if r < 0 && r != -16 {
        diag_code("zik-init: mount devtmpfs on /dev failed: ", r);
    }
    let r = unsafe { mount(b"proc\0".as_ptr(), b"/proc\0".as_ptr(), b"proc\0".as_ptr(), 0, core::ptr::null()) };
    if r < 0 && r != -16 {
        diag_code("zik-init: mount proc on /proc failed: ", r);
    }
    let r = unsafe { mount(b"sysfs\0".as_ptr(), b"/sys\0".as_ptr(), b"sysfs\0".as_ptr(), 0, core::ptr::null()) };
    if r < 0 && r != -16 {
        diag_code("zik-init: mount sysfs on /sys failed: ", r);
    }
}

/// devtmpfs normally creates these; if it is missing, make the two nodes zik-init needs.
fn ensure_dev_nodes() {
    unsafe {
        // /dev/console = char 5:1, /dev/null = char 1:3
        let r = mknodat(b"/dev/console\0".as_ptr(), S_IFCHR | 0o600, makedev(5, 1));
        if r < 0 && r != -17 {
            diag_code("zik-init: mknod /dev/console failed: ", r);
        }
        let r = mknodat(b"/dev/null\0".as_ptr(), S_IFCHR | 0o666, makedev(1, 3));
        if r < 0 && r != -17 {
            diag_code("zik-init: mknod /dev/null failed: ", r);
        }
    }
}

/// Open /dev/console (or /dev/tty0, /dev/ttyS0 as fallbacks) and make it fd 0, 1, 2.
/// Returns the opened fd (>= 0) or the negative errno of the last attempt.
fn attach_console() -> isize {
    unsafe {
        for p in [b"/dev/console\0".as_ptr(), b"/dev/tty0\0".as_ptr(), b"/dev/ttyS0\0".as_ptr()] {
            let fd = openat(p, O_RDWR, 0);
            if fd >= 0 {
                dup2(fd, 0);
                dup2(fd, 1);
                dup2(fd, 2);
                if fd > 2 {
                    close(fd);
                }
                return fd;
            }
        }
        -1
    }
}

/// Default hostname at boot: ZIKOS (the shell prompt follows it dynamically).
fn set_default_hostname() {
    unsafe {
        sethostname(b"ZIKOS".as_ptr(), 5);
    }
    set_prompt_hostname(DEFAULT_HOSTNAME);
}

fn banner() {
    let u = uname();
    put("\n");
    put("  ______ _ _    _          ____   ___  ____  \n");
    put(" |__  /_(_) | _(_)_ __ _  _/ __ \\ / _ \\/ ___| \n");
    put("   / /| | | |/ / | '__| || \\ | | | | | \\___ \\ \n");
    put("  / /_| | |   <| | |  | || | |_| | |_| |___) |\n");
    put(" /____|_|_|_|\\_\\_|_|   \\_, |\\___/ \\___/|____/ \n");
    put("                        |__/                  \n");
    put("\n");
    out!("  ZikriyonOS 1.2.2  —  Kernel: ZIKOS\n");
    out!("  Linux {} {} {}\n", cstr(&u.release), cstr(&u.machine), cstr(&u.sysname));
    out!("  PID 1: zik-init (Rust, static, no BusyBox)\n");
    put("  Type 'help' for the built-in commands.\n\n");
}

// The kernel enters _start with RSP 16-byte aligned (argc at [rsp]); the SysV C ABI
// expects RSP % 16 == 8 on function entry. Align the stack and call zik_start so
// every call inside (SSE movaps included) is correctly aligned.
core::arch::global_asm!(
    ".section .text.start, \"ax\"",
    ".globl _start",
    "_start:",
    "xor ebp, ebp",
    "and rsp, -16",
    "call zik_start",
    "ud2",
);

#[no_mangle]
pub extern "C" fn zik_start() -> ! {
    mount_all();
    ensure_dev_nodes();
    let cfd = attach_console();
    if cfd < 0 {
        diag_code("zik-init: cannot open /dev/console (tried console, tty0, ttyS0): ", cfd);
    }

    set_default_hostname();
    banner();

    let mut line = [0u8; 1024];
    let mut eof_count = 0u32;
    loop {
        print_prompt();
        match read_line(&mut line) {
            Some(n) => {
                eof_count = 0;
                let s = core::str::from_utf8(&line[..n]).unwrap_or("");
                shell::run(s);
            }
            None => {
                eof_count += 1;
                let err = unsafe { shell::LAST_READ_ERR };
                if eof_count <= 3 {
                    diag("\n");
                    diag_code("zik-init: stdin read failed (0 = EOF, <0 = errno): ", err);
                    diag("zik-init: trying to re-attach /dev/console ...\n");
                    let r = attach_console();
                    if r < 0 {
                        diag_code("zik-init: re-attach /dev/console failed: ", r);
                    }
                    unsafe {
                        sleep_ms(500);
                    }
                    continue;
                }
                diag("\n");
                diag_code("zik-init: no usable console after 3 retries — last stdin error: ", err);
                break;
            }
        }
    }

    // PID 1 must never return/exit silently: say why, wait so it can be read, then halt.
    diag("ZikriyonOS: zik-init (PID 1) exiting — halting. Reason: the console could not be read.\n");
    diag("ZikriyonOS: check the GRUB entry (use 'Safe Console / nomodeset' in VirtualBox) and the serial log.\n");
    unsafe {
        sleep_ms(2000);
    }
    halt_forever();
}
