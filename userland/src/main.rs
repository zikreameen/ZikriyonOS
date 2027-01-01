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

#[path = "../../core/fb/mod.rs"] mod fb;
#[path = "../../core/display/mod.rs"] pub mod display;
#[path = "../../core/input/mod.rs"] pub mod input;
#[path = "../../core/compositor/mod.rs"] pub mod compositor;
#[path = "../../shell/zdm/mod.rs"] pub mod zdm;
#[path = "../../shell/zds/mod.rs"] pub mod zds;
#[path = "../../shell/process/mod.rs"] pub mod process;
#[path = "../../shell/mod.rs"] mod shell;
#[path = "../../core/sys/mod.rs"] mod sys;
mod tls;
#[path = "../../shell/wm/mod.rs"] mod wm;

pub static mut PROCESS_MANAGER: process::ProcessManager = process::ProcessManager::new();
pub static mut ZDS_PROBE_LAUNCHED: bool = false;
pub static mut INPUTD_LAUNCHED: bool = false;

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
    diag("\nZikriyonOS: zik-init (PID 1) panicked — holding here. See the messages above.\n");
    hold_forever();
}

/// PID 1 must never return and must not ask the kernel to halt: that only prints
/// "reboot: System halted" and the screen scrolls away. Print the reason once, then
/// sleep forever so the message stays readable (and the serial log keeps it).
fn hold_forever() -> ! {
    diag("ZikriyonOS: zik-init (PID 1) is holding — the machine is idle, not rebooted.\n");
    diag("ZikriyonOS: check the zik-init lines above for the errno; try the GRUB 'Safe Console / nomodeset' entry.\n");
    loop {
        unsafe {
            sleep_ms(1000);
        }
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

/// ZikriyonOS wordmark — figlet "standard" font, spells Z-i-k-r-i-y-o-n-O-S.
const BANNER_ART: &str = r#" ______ _         _                    ___  ____
|__  (_) | ___ __(_)_   _  ___  _ __  / _ \/ ___|
  / /| | |/ / '__| | | | |/ _ \| '_ \| | | \___ \
 / /_| |   <| |  | | |_| | (_) | | | | |_| |___) |
/____|_|_|\_\_|  |_|\__, |\___/|_| |_|\___/|____/
                    |___/
"#;

/// Run the init script /etc/zikrc (one zik-sh builtin per line, '#' comments, blank
/// lines ignored) before the interactive shell starts — a simple rc hook.
fn run_rc() {
    let mut buf = [0u8; 2048];
    let n = shell::read_file("/etc/zikrc", &mut buf);
    if n <= 0 {
        return;
    }
    let text = core::str::from_utf8(&buf[..n as usize]).unwrap_or("");
    for line in text.lines() {
        let l = line.trim();
        if l.is_empty() || l.starts_with('#') {
            continue;
        }
        shell::run(l);
    }
}

fn banner() {
    let u = uname();
    put("\n");
    put(BANNER_ART);
    put("\n");
    out!("  ZikriyonOS 32.0.0  —  Kernel: ZIKOS\n");
    out!("  Linux {} {} {}\n", cstr(&u.release), cstr(&u.machine), cstr(&u.sysname));
    out!("  PID 1: zik-init (Rust, static, no BusyBox)\n");
    put("  Type 'help' for the built-in commands.\n\n");
}

// The kernel enters _start with RSP 16-byte aligned (argc at [rsp]); the SysV C ABI
// expects RSP % 16 == 8 on function entry. Align the stack and call zik_start so
// every call inside (SSE movaps included) is correctly aligned.
const START_MSG: &str = "zik-init: _start reached (PID 1)\n";
// compile-time guard: the asm literal below must stay the same length as START_MSG
const _: [(); 33] = [(); START_MSG.len()];

core::arch::global_asm!(
    ".section .text.start, \"ax\"",
    ".globl _start",
    "_start:",
    "xor ebp, ebp",
    "and rsp, -16",
    // First instructions of PID 1: a raw write(2) marker on fd 1 and fd 2, before any
    // Rust code, heap, MM or mount logic runs. If this line never appears the kernel
    // did not reach /init at all.
    "lea rsi, [rip + zik_start_msg]",
    "mov edx, 33",
    "mov edi, 1",
    "mov eax, 1",
    "syscall",
    "call zik_start",
    "ud2",
    ".section .rodata",
    "zik_start_msg:",
    ".ascii \"zik-init: _start reached (PID 1)\n\"",
    "zik_start_msg_end:",
);

/// Very first Rust code: say we are alive on every console we can reach
/// (stdout/stderr, /dev/console and the serial console /dev/ttyS0).
fn early_diag() {
    let msg = b"zik-init: PID 1 entered, mounting /proc /sys /dev\n";
    unsafe {
        write(1, msg.as_ptr(), msg.len());
        // also reach /dev/console and the serial console /dev/ttyS0 — but skip a device
        // that is already fd 1 (same st_rdev) so the line is not printed twice
        let seen = fd_rdev(1);
        for p in [b"/dev/console\0".as_ptr(), b"/dev/ttyS0\0".as_ptr()] {
            let fd = openat(p, O_WRONLY, 0);
            if fd >= 0 {
                if fd_rdev(fd) != seen {
                    write(fd, msg.as_ptr(), msg.len());
                }
                close(fd);
            }
        }
    }
}

/// Register /dev/tty0 (screen) and /dev/ttyS0 (serial) as extra output fds, so the
/// banner, prompt and command output appear on BOTH, whichever console the kernel
/// picked for /dev/console (console= order decides that).
/// Read /sys/class/tty/console/active: console names in registration order; the LAST
/// token is the preferred console = what /dev/console is attached to.
fn preferred_console() -> [u8; 16] {
    let mut out = [0u8; 16];
    let mut buf = [0u8; 256];
    let fd = unsafe { openat(b"/sys/class/tty/console/active\0".as_ptr(), O_RDONLY, 0) };
    if fd < 0 {
        return out;
    }
    let n = unsafe { read(fd, buf.as_mut_ptr(), buf.len()) };
    unsafe {
        close(fd);
    }
    if n <= 0 {
        return out;
    }
    let s = match core::str::from_utf8(&buf[..n as usize]) {
        Ok(s) => s,
        Err(_) => return out,
    };
    let last = s.split_whitespace().last().unwrap_or("");
    let b = last.as_bytes();
    let m = if b.len() > 15 { 15 } else { b.len() };
    let mut i = 0;
    while i < m {
        out[i] = b[i];
        i += 1;
    }
    out
}

/// Make the shell reach BOTH the screen (tty0) and the serial console (ttyS0):
/// /dev/console is already the preferred console (console= order decides which),
/// so add the other one as an extra output fd and, if it is the serial tty, as a
/// second input fd (poll-based) so typing works on keyboard and on serial.
fn setup_extra_consoles() {
    let pref = preferred_console();
    let pref_s = core::str::from_utf8(&pref).unwrap_or("");
    let pref_s = pref_s.trim_end_matches('\0');
    for name in ["tty0", "ttyS0"] {
        if name == pref_s {
            continue;
        }
        let mut path = [0u8; 32];
        let pre = b"/dev/";
        let mut n = 0;
        while n < pre.len() {
            path[n] = pre[n];
            n += 1;
        }
        for &c in name.as_bytes() {
            if n < 30 {
                path[n] = c;
                n += 1;
            }
        }
        path[n] = 0;
        unsafe {
            let fd = openat(path.as_ptr(), O_WRONLY, 0);
            if fd >= 0 {
                add_out_fd(fd);
            }
            if name == "ttyS0" {
                let ifd = openat(path.as_ptr(), O_RDONLY, 0);
                if ifd >= 0 {
                    add_in_fd(ifd);
                }
            }
        }
    }
}

#[no_mangle]
pub extern "C" fn zik_start() -> ! {
    early_diag();
    mount_all();
    ensure_dev_nodes();
    let cfd = attach_console();
    if cfd < 0 {
        diag_code("zik-init: cannot open /dev/console (tried console, tty0, ttyS0): ", cfd);
    }
    setup_extra_consoles();

    set_default_hostname();
    banner();
    crate::wm::splash(); // boot splash (logo) — skipped when there is no framebuffer
    run_rc();
    shell::boot_persist();
    // optional GUI autostart: `gui on` writes /etc/autogui; the GRUB "Desktop" entry
    // passes zikgui on the kernel command line (direct desktop, no shell first).
    {
        let mut cmdline = [0u8; 512];
        let n = unsafe { shell::read_file("/proc/cmdline", &mut cmdline) };
        let mut want = false;
        if n > 0 {
            let t = core::str::from_utf8(&cmdline[..n as usize]).unwrap_or("");
            if t.contains("zikgui") {
                want = true;
            }
        }
        if !want {
            let fd = unsafe { openat(b"/etc/autogui\0".as_ptr(), O_RDONLY, 0) };
            if fd >= 0 {
                unsafe { close(fd) };
                want = true;
            }
        }
        if want {
            shell::run("gui");
        }
    }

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

    // PID 1 must never return/exit silently: say why, then hold (sleep) so it stays readable.
    diag("ZikriyonOS: zik-init (PID 1) leaving the shell loop. Reason: the console could not be read.\n");
    diag("ZikriyonOS: check the GRUB entry (use 'Safe Console / nomodeset' in VirtualBox) and the serial log.\n");
    unsafe {
        sleep_ms(2000);
    }
    hold_forever();
}
