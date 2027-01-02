#![no_std]
#![no_main]
#[path = "../zds_app.rs"] mod zds_app;
use core::panic::PanicInfo;
#[no_mangle] pub extern "C" fn app_main()->! { zds_app::run(zds_app::AppKind::Settings) }
#[panic_handler] fn panic(_: &PanicInfo)->! { unsafe { core::arch::asm!("mov rax, 231","mov rdi, 127","syscall",options(noreturn)); } }
