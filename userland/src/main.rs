//! zik-init — ZikriyonOS PID 1 (no_std, no libc, no BusyBox).
//!
//! Boot sequence:
//!   1. mount /proc, /sys, /dev (devtmpfs)
//!   2. set the default hostname to ZIKOS (prompt: zikriyon@ZIKOS:~$)
//!   3. print the ZikriyonOS (Kernel: ZIKOS) welcome banner
//!   4. run the built-in zik-sh shell on the console

#![no_std]
#![no_main]

mod shell;
mod sys;

use core::panic::PanicInfo;
use shell::*;
use sys::*;

#[panic_handler]
fn panic(_info: &PanicInfo) -> ! {
    let _ = core::fmt::Write::write_str(&mut Out, "\nZikriyonOS: zik-init panicked — halting\n");
    unsafe {
        reboot(RB_HALT_SYSTEM);
    }
    loop {
        unsafe { core::arch::asm!("hlt", options(nomem, nostack)) };
    }
}

fn mount_all() {
    unsafe {
        // devtmpfs on /dev
        mount(
            b"devtmpfs\0".as_ptr(),
            b"/dev\0".as_ptr(),
            b"devtmpfs\0".as_ptr(),
            0,
            core::ptr::null(),
        );
        // procfs on /proc
        mount(
            b"proc\0".as_ptr(),
            b"/proc\0".as_ptr(),
            b"proc\0".as_ptr(),
            0,
            core::ptr::null(),
        );
        // sysfs on /sys
        mount(
            b"sysfs\0".as_ptr(),
            b"/sys\0".as_ptr(),
            b"sysfs\0".as_ptr(),
            0,
            core::ptr::null(),
        );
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
    out!("  ZikriyonOS 1.2.1  —  Kernel: ZIKOS\n");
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
    set_default_hostname();
    banner();

    let mut line = [0u8; 1024];
    loop {
        print_prompt();
        match read_line(&mut line) {
            Some(n) => {
                let s = core::str::from_utf8(&line[..n]).unwrap_or("");
                shell::run(s);
            }
            None => {
                // stdin closed: nothing more to do
                put("\n");
                break;
            }
        }
    }

    // PID 1 must never return; halt the machine.
    put("ZikriyonOS: init exiting — halting\n");
    unsafe {
        sync();
        reboot(RB_HALT_SYSTEM);
    }
    loop {
        unsafe { core::arch::asm!("hlt", options(nomem, nostack)) };
    }
}
