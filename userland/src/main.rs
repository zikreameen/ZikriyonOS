//! zik-init — ZikriyonOS PID 1 (no_std, no libc, no BusyBox).
//!
//! Boot sequence:
//!   1. mount /proc, /sys, /dev (devtmpfs)
//!   2. print the ZikriyonOS (Kernel: ZIKOS) welcome banner
//!   3. run the built-in zik-sh shell on the console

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
    out!("  ZikriyonOS 1.0  —  Kernel: ZIKOS\n");
    out!("  Linux {} {} {}\n", cstr(&u.release), cstr(&u.machine), cstr(&u.sysname));
    out!("  PID 1: zik-init (Rust, static, no BusyBox)\n");
    put("  Type 'help' for the built-in commands.\n\n");
}

#[no_mangle]
pub extern "C" fn _start() -> ! {
    mount_all();
    banner();

    let mut line = [0u8; 1024];
    loop {
        put(PROMPT);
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
