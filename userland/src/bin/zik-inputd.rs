//! zik-inputd — standalone physical input producer for ZikriyonOS.
//!
//! The daemon scans 32 evdev event nodes, classifies keyboard/pointer/touch
//! devices, and bridges records to ZDS and WM input FIFOs. PID 1 supervises it.

#![no_std]
#![no_main]

use core::arch::asm;
use core::panic::PanicInfo;

const SYS_READ: usize = 0;
const SYS_WRITE: usize = 1;
const SYS_CLOSE: usize = 3;
const SYS_OPENAT: usize = 257;
const SYS_SOCKET: usize = 41;
const SYS_CONNECT: usize = 42;
const SYS_POLL: usize = 7;
const SYS_NANOSLEEP: usize = 35;
const SYS_EXIT_GROUP: usize = 231;
const SYS_GETPID: usize = 39;
const AT_FDCWD: isize = -100;
const O_RDONLY: usize = 0;
const O_NONBLOCK: usize = 0x800;
const AF_UNIX: usize = 1;
const SOCK_STREAM: usize = 1;
const EINTR: isize = -4;
const EAGAIN: isize = -11;
const EV_KEY: u16 = 1;
const EV_REL: u16 = 2;
const EV_ABS: u16 = 3;
const SOURCE_IDS: [u8; 3] = [0, 1, 2];
const SOURCE_KINDS: [u8; 3] = [1, 2, 3];
const WM_FIFO_PATHS: [&[u8]; 3] = [b"/tmp/zikriyon-keyboard.events\0", b"/tmp/zikriyon-pointer.events\0", b"/tmp/zikriyon-touch.events\0"];

#[repr(C)]
struct SockAddrUn { family: u16, path: [u8; 108] }
#[repr(C)]
#[derive(Clone, Copy)]
struct PollFd { fd: i32, events: i16, revents: i16 }
#[repr(C)]
struct Timespec { seconds: i64, nanoseconds: i64 }

#[inline(always)]
unsafe fn syscall3(number: usize, a1: usize, a2: usize, a3: usize) -> isize {
    let result: isize;
    asm!(
        "syscall",
        inlateout("rax") number as isize => result,
        in("rdi") a1, in("rsi") a2, in("rdx") a3,
        lateout("rcx") _, lateout("r11") _, options(nostack)
    );
    result
}

#[inline(always)]
unsafe fn syscall4(number: usize, a1: usize, a2: usize, a3: usize, a4: usize) -> isize {
    let result: isize;
    asm!(
        "syscall",
        inlateout("rax") number as isize => result,
        in("rdi") a1, in("rsi") a2, in("rdx") a3, in("r10") a4,
        lateout("rcx") _, lateout("r11") _, options(nostack)
    );
    result
}

#[inline(always)]
unsafe fn syscall0(number: usize) -> isize {
    let result: isize;
    asm!(
        "syscall",
        inlateout("rax") number as isize => result,
        lateout("rcx") _, lateout("r11") _, options(nostack)
    );
    result
}

#[inline(always)]
unsafe fn syscall2(number: usize, a1: usize, a2: usize) -> isize {
    let result: isize;
    asm!(
        "syscall",
        inlateout("rax") number as isize => result,
        in("rdi") a1, in("rsi") a2,
        lateout("rcx") _, lateout("r11") _, options(nostack)
    );
    result
}

unsafe fn openat(path: *const u8, flags: usize) -> isize {
    syscall4(SYS_OPENAT, AT_FDCWD as usize, path as usize, flags, 0)
}
unsafe fn read(fd: isize, out: *mut u8, len: usize) -> isize {
    syscall3(SYS_READ, fd as usize, out as usize, len)
}
unsafe fn write(fd: isize, bytes: *const u8, len: usize) -> isize {
    syscall3(SYS_WRITE, fd as usize, bytes as usize, len)
}
unsafe fn close(fd: isize) { let _ = syscall3(SYS_CLOSE, fd as usize, 0, 0); }
unsafe fn sleep_ms(ms: u64) {
    let ts = Timespec { seconds: (ms / 1000) as i64, nanoseconds: ((ms % 1000) * 1_000_000) as i64 };
    let _ = syscall2(SYS_NANOSLEEP, &ts as *const Timespec as usize, 0);
}
fn exit(code: i32) -> ! {
    unsafe {
        syscall3(SYS_EXIT_GROUP, code as usize, 0, 0);
        loop { asm!("ud2", options(noreturn)); }
    }
}

#[no_mangle]
pub unsafe extern "C" fn memset(dst: *mut u8, value: i32, len: usize) -> *mut u8 {
    let mut i = 0; while i < len { core::ptr::write_volatile(dst.add(i), value as u8); i += 1; } dst
}
#[no_mangle]
pub unsafe extern "C" fn memcpy(dst: *mut u8, src: *const u8, len: usize) -> *mut u8 {
    let mut i = 0; while i < len { core::ptr::write_volatile(dst.add(i), core::ptr::read_volatile(src.add(i))); i += 1; } dst
}

fn contains_ascii(haystack: &[u8], needle: &[u8]) -> bool {
    if needle.is_empty() || needle.len() > haystack.len() { return false; }
    let mut i = 0;
    while i + needle.len() <= haystack.len() {
        let mut j = 0;
        while j < needle.len() {
            let a = haystack[i + j].to_ascii_lowercase();
            let b = needle[j].to_ascii_lowercase();
            if a != b { break; }
            j += 1;
        }
        if j == needle.len() { return true; }
        i += 1;
    }
    false
}

/// Parse one Linux sysfs capability bitmap. Words are printed most-significant
/// first, while event codes are numbered from the least-significant word.
fn bitmap_has(bytes: &[u8], bit: usize) -> bool {
    let wanted_word = bit / 32;
    let mut words = [0u32; 16];
    let mut count = 0usize;
    let mut cursor = 0usize;
    while cursor < bytes.len() && count < words.len() {
        while cursor < bytes.len() && bytes[cursor].is_ascii_whitespace() {
            cursor += 1;
        }
        if cursor >= bytes.len() { break; }
        let mut value = 0u32;
        let mut digits = 0usize;
        while cursor < bytes.len() {
            let byte = bytes[cursor].to_ascii_lowercase();
            let digit = match byte {
                b'0'..=b'9' => (byte - b'0') as u32,
                b'a'..=b'f' => (byte - b'a' + 10) as u32,
                _ => break,
            };
            value = value.wrapping_shl(4) | digit;
            digits += 1;
            cursor += 1;
        }
        if digits == 0 { return false; }
        words[count] = value;
        count += 1;
        while cursor < bytes.len() && bytes[cursor].is_ascii_whitespace() {
            cursor += 1;
        }
    }
    if wanted_word >= count { return false; }
    let index = count - 1 - wanted_word;
    (words[index] & (1u32 << (bit % 32))) != 0
}

unsafe fn read_capability(index: u8, name: &[u8], out: &mut [u8; 256]) -> usize {
    let mut path = [0u8; 96];
    if !append_event_path(&mut path, b"/sys/class/input/event", index, b"/device/capabilities/") {
        return 0;
    }
    let prefix_len = b"/sys/class/input/event".len()
        + if index >= 10 { 2 } else { 1 }
        + b"/device/capabilities/".len();
    if prefix_len + name.len() + 1 > path.len() { return 0; }
    path[prefix_len..prefix_len + name.len()].copy_from_slice(name);
    path[prefix_len + name.len()] = 0;
    let fd = openat(path.as_ptr(), O_RDONLY);
    if fd < 0 { return 0; }
    let count = read(fd, out.as_mut_ptr(), out.len());
    close(fd);
    if count > 0 { count as usize } else { 0 }
}

/// Prefer the kernel's advertised event capabilities over human-readable names.
/// Names remain a fallback for unusual devices with incomplete sysfs metadata.
unsafe fn classify_capabilities(index: u8) -> u8 {
    let mut key = [0u8; 256];
    let mut rel = [0u8; 256];
    let mut abs = [0u8; 256];
    let key_len = read_capability(index, b"key", &mut key);
    let rel_len = read_capability(index, b"rel", &mut rel);
    let abs_len = read_capability(index, b"abs", &mut abs);
    if key_len == 0 && rel_len == 0 && abs_len == 0 { return 3; }

    let has_key = |code: usize| key_len != 0 && bitmap_has(&key[..key_len], code);
    let has_rel = |code: usize| rel_len != 0 && bitmap_has(&rel[..rel_len], code);
    let has_abs = |code: usize| abs_len != 0 && bitmap_has(&abs[..abs_len], code);
    let touch_button = has_key(330);
    let multitouch_axes = has_abs(53) && has_abs(54);
    let absolute_axes = has_abs(0) && has_abs(1);

    if multitouch_axes || (absolute_axes && touch_button) {
        return 2;
    }
    if has_rel(0) && has_rel(1) {
        return 1;
    }
    if has_key(30) && has_key(28) && has_key(57) {
        return 0;
    }
    // Absolute pen/tablet devices are pointer-like unless they advertise touch.
    if absolute_axes && (has_key(320) || has_key(321) || has_key(272)) {
        return 1;
    }
    3
}

fn append_event_path(out: &mut [u8], prefix: &[u8], index: u8, suffix: &[u8]) -> bool {
    let mut at = prefix.len();
    if at + 2 + suffix.len() > out.len() { return false; }
    out[..at].copy_from_slice(prefix);
    if index >= 10 {
        out[at] = b'0' + index / 10;
        out[at + 1] = b'0' + index % 10;
        at += 2;
    } else {
        out[at] = b'0' + index;
        at += 1;
    }
    out[at..at + suffix.len()].copy_from_slice(suffix);
    true
}

unsafe fn discover_devices(fds: &mut [isize; 3]) {
    let mut index = 0u8;
    while index < 32 {
        let mut name_path = [0u8; 64];
        if append_event_path(&mut name_path, b"/sys/class/input/event", index, b"/device/name\0") {
            let name_fd = openat(name_path.as_ptr(), O_RDONLY);
            if name_fd >= 0 {
                let mut name = [0u8; 128];
                let count = read(name_fd, name.as_mut_ptr(), name.len());
                close(name_fd);
                if count > 0 {
                    let bytes = &name[..count as usize];
                    // Kernel capability bitmaps are authoritative when present;
                    // device names provide a compatibility fallback.
                    let _ = write_all(1, b"zik-inputd: sysfs event node found\n");
                    let capability_kind = classify_capabilities(index);
                    let kind = if capability_kind < 3 {
                        capability_kind
                    } else if contains_ascii(bytes, b"keyboard") || contains_ascii(bytes, b"kbd") {
                        0
                    } else if contains_ascii(bytes, b"touchscreen")
                        || contains_ascii(bytes, b"touch screen")
                        || (contains_ascii(bytes, b"touch")
                            && !contains_ascii(bytes, b"touchpad")
                            && !contains_ascii(bytes, b"trackpad"))
                        || contains_ascii(bytes, b"digitizer") {
                        2
                    } else if contains_ascii(bytes, b"mouse")
                        || contains_ascii(bytes, b"touchpad")
                        || contains_ascii(bytes, b"trackpad")
                        || contains_ascii(bytes, b"trackpoint")
                        || contains_ascii(bytes, b"pointing stick")
                        || contains_ascii(bytes, b"pointer")
                        || contains_ascii(bytes, b"tablet") {
                        1
                    } else { 3 };
                    let slot = kind as usize;
                    if slot < 3 && fds[slot] < 0 {
                        let mut device_path = [0u8; 32];
                        if append_event_path(&mut device_path, b"/dev/input/event", index, b"\0") {
                            let fd = openat(device_path.as_ptr(), O_RDONLY | O_NONBLOCK);
                            if fd >= 0 {
                                fds[slot] = fd;
                                let _ = write_all(1, b"zik-inputd: evdev device opened\n");
                            } else {
                                let _ = write_all(1, b"zik-inputd: evdev device open failed\n");
                            }
                        }
                    }
                }
            }
        }
        index += 1;
    }
}
unsafe fn open_wm_fifo(index: usize) -> isize {
    openat(WM_FIFO_PATHS[index].as_ptr(), 1 | O_NONBLOCK)
}

unsafe fn report_evdev_sources(fds: &[isize; 3]) {
    let _ = write_all(1, b"zik-inputd: evdev keyboard=");
    let _ = write_all(1, if fds[0] >= 0 { b"1" } else { b"0" });
    let _ = write_all(1, b" pointer=");
    let _ = write_all(1, if fds[1] >= 0 { b"1" } else { b"0" });
    let _ = write_all(1, b" touch=");
    let _ = write_all(1, if fds[2] >= 0 { b"1" } else { b"0" });
    let _ = write_all(1, b"\n");
}
unsafe fn write_wm_event(fd: isize, record: &[u8; 24]) -> bool {
    let is_critical = u16::from_ne_bytes([record[16], record[17]]) == EV_KEY;
    let mut attempts = 0usize;
    loop {
        let written = write(fd, record.as_ptr(), record.len());
        if written == record.len() as isize { return true; }
        if written == -EAGAIN && !is_critical { return true; } // coalesce/drop motion under backpressure
        if written == -EAGAIN && attempts < 8 {
            attempts += 1;
            sleep_ms(1);
            continue;
        }
        return false;
    }
}

unsafe fn connect_server() -> isize {
    let fd = syscall3(SYS_SOCKET, AF_UNIX, SOCK_STREAM, 0);
    if fd < 0 { return fd; }
    let path = b"/tmp/zikriyon-input.sock\0";
    let mut address = SockAddrUn { family: AF_UNIX as u16, path: [0; 108] };
    address.path[..path.len()].copy_from_slice(path);
    let length = core::mem::size_of::<u16>() + path.len();
    let connected = syscall3(SYS_CONNECT, fd as usize, &address as *const SockAddrUn as usize, length);
    if connected < 0 { close(fd); return connected; }
    fd
}

unsafe fn write_all(fd: isize, bytes: &[u8]) -> bool {
    let mut offset = 0;
    while offset < bytes.len() {
        let n = write(fd, bytes[offset..].as_ptr(), bytes.len() - offset);
        if n == -EINTR { continue; }
        if n <= 0 { return false; }
        offset += n as usize;
    }
    true
}

fn put_u16(out: &mut [u8], at: usize, value: u16) { out[at..at+2].copy_from_slice(&value.to_le_bytes()); }
fn put_u32(out: &mut [u8], at: usize, value: u32) { out[at..at+4].copy_from_slice(&value.to_le_bytes()); }
fn put_i32(out: &mut [u8], at: usize, value: i32) { out[at..at+4].copy_from_slice(&value.to_le_bytes()); }
fn put_i64(out: &mut [u8], at: usize, value: i64) { out[at..at+8].copy_from_slice(&value.to_le_bytes()); }

unsafe fn send_source(fd: isize, id: u8, kind: u8, generation: u32, connected: bool) -> bool {
    let mut frame = [0u8; 40];
    frame[0..4].copy_from_slice(b"ZIN1");
    put_u16(&mut frame, 4, 1);
    put_u16(&mut frame, 6, if connected { 1 } else { 2 });
    put_u32(&mut frame, 8, 20);
    frame[12] = id;
    frame[13] = kind;
    put_u32(&mut frame, 16, generation);
    write_all(fd, &frame[..20])
}

unsafe fn discover_and_announce(
    socket: isize,
    fds: &mut [isize; 3],
    generations: &mut [u32; 3],
) -> bool {
    let mut before = [false; 3];
    let mut index = 0usize;
    while index < 3 {
        before[index] = fds[index] >= 0;
        index += 1;
    }
    discover_devices(fds);
    index = 0;
    while index < 3 {
        if !before[index] && fds[index] >= 0 {
            generations[index] = generations[index].wrapping_add(1);
            if generations[index] == 0 { generations[index] = 1; }
            if !send_source(
                socket,
                SOURCE_IDS[index],
                SOURCE_KINDS[index],
                generations[index],
                true,
            ) {
                return false;
            }
        }
        index += 1;
    }
    true
}

unsafe fn send_event(fd: isize, id: u8, kind: u8, generation: u32, bytes: &[u8; 24]) -> bool {
    let seconds = i64::from_ne_bytes(bytes[0..8].try_into().unwrap());
    let micros = i64::from_ne_bytes(bytes[8..16].try_into().unwrap());
    let event_type = u16::from_ne_bytes([bytes[16], bytes[17]]);
    let code = u16::from_ne_bytes([bytes[18], bytes[19]]);
    let value = i32::from_ne_bytes(bytes[20..24].try_into().unwrap());
    if seconds < 0 || !(0..1_000_000).contains(&micros) { return true; }
    if event_type != EV_KEY && event_type != EV_REL && event_type != EV_ABS { return true; }

    let mut frame = [0u8; 40];
    frame[0..4].copy_from_slice(b"ZIN1");
    put_u16(&mut frame, 4, 1);
    put_u16(&mut frame, 6, 3);
    put_u32(&mut frame, 8, 40);
    frame[12] = id;
    frame[13] = kind;
    put_u32(&mut frame, 16, generation);
    put_i64(&mut frame, 20, seconds);
    put_i32(&mut frame, 28, micros as i32);
    put_u16(&mut frame, 32, event_type);
    put_u16(&mut frame, 34, code);
    put_i32(&mut frame, 36, value);
    write_all(fd, &frame)
}

#[no_mangle]
pub extern "C" fn zik_inputd_main() -> ! {
    unsafe {
        let _ = write_all(1, b"zik-inputd: daemon entered\n");
        let mut fds = [-1isize; 3];
        // PID-derived generations advance across supervised process restarts;
        // per-device reconnects increment this seed within the same process.
        let mut generation_seed = syscall0(SYS_GETPID) as u32;
        if generation_seed == 0 { generation_seed = 1; }
        let mut generations = [generation_seed; 3];
        let mut discovery_reported = false;
        while fds.iter().all(|fd| *fd < 0) {
            discover_devices(&mut fds);
            if fds.iter().all(|fd| *fd < 0) {
                if !discovery_reported {
                    let _ = write_all(1, b"zik-inputd: no evdev input devices discovered yet\n");
                    discovery_reported = true;
                }
                sleep_ms(1000);
            }
        }
        report_evdev_sources(&fds);
        let mut socket = connect_server();
        while socket < 0 {
            sleep_ms(500);
            socket = connect_server();
        }
        let mut i = 0usize;
        while i < 3 {
            if fds[i] >= 0 {
                if !send_source(socket, SOURCE_IDS[i], SOURCE_KINDS[i], generations[i], true) {
                    close(socket); exit(4);
                }
            }
            i += 1;
        }

        let mut wm_fds = [open_wm_fifo(0), open_wm_fifo(1), open_wm_fifo(2)];
        while wm_fds[0] < 0 || wm_fds[1] < 0 || wm_fds[2] < 0 {
            if wm_fds[0] < 0 { wm_fds[0] = open_wm_fifo(0); }
            if wm_fds[1] < 0 { wm_fds[1] = open_wm_fifo(1); }
            if wm_fds[2] < 0 { wm_fds[2] = open_wm_fifo(2); }
            if wm_fds.iter().any(|fd| *fd < 0) { sleep_ms(50); }
        }

        let mut pollfds = [PollFd { fd: -1, events: 1, revents: 0 }; 3];
        let mut records = [[0u8; 24]; 3];
        let mut used = [0usize; 3];
        let mut discovery_cycles = 0u32;
        loop {
            let mut k = 0usize;
            while k < 3 {
                pollfds[k] = PollFd { fd: fds[k] as i32, events: 1, revents: 0 };
                k += 1;
            }
            let ready = syscall3(SYS_POLL, pollfds.as_mut_ptr() as usize, 3, 1000);
            if ready == -EINTR { continue; }
            if ready < 0 { close(socket); exit(6); }
            if ready == 0 {
                if !discover_and_announce(socket, &mut fds, &mut generations) {
                    close(socket); exit(8);
                }
                discovery_cycles = 0;
                continue;
            }

            let mut slot = 0usize;
            while slot < 3 {
                if fds[slot] >= 0 && pollfds[slot].revents & (1 | 8 | 16 | 32) != 0 {
                    let n = read(fds[slot], records[slot][used[slot]..].as_mut_ptr(), 24 - used[slot]);
                    if n == -EAGAIN || n == -EINTR {
                        slot += 1; continue;
                    }
                    if n <= 0 {
                        let _ = send_source(socket, SOURCE_IDS[slot], SOURCE_KINDS[slot], generations[slot], false);
                        close(fds[slot]); fds[slot] = -1;
                        slot += 1; continue;
                    }
                    used[slot] += n as usize;
                    if used[slot] == 24 {
                        if slot < 3 {
                            if wm_fds[slot] < 0 { wm_fds[slot] = open_wm_fifo(slot); }
                            let is_f1_press = slot == 0
                                && u16::from_ne_bytes([records[slot][16], records[slot][17]]) == EV_KEY
                                && u16::from_ne_bytes([records[slot][18], records[slot][19]]) == 59
                                && i32::from_ne_bytes(records[slot][20..24].try_into().unwrap()) == 1;
                            if is_f1_press {
                                let _ = write_all(1, b"zik-inputd: forwarding F1 to WM FIFO\\n");
                            }
                            if wm_fds[slot] >= 0 {
                                let written = write_wm_event(wm_fds[slot], &records[slot]);
                                if is_f1_press {
                                    let _ = write_all(1, if written { b"zik-inputd: WM FIFO accepted F1\\n" } else { b"zik-inputd: WM FIFO rejected F1\\n" });
                                }
                                if !written {
                                    close(wm_fds[slot]);
                                    wm_fds[slot] = -1;
                                }
                            } else if is_f1_press {
                                let _ = write_all(1, b"zik-inputd: WM keyboard FIFO unavailable\\n");
                            }
                        }
                        if !send_event(socket, SOURCE_IDS[slot], SOURCE_KINDS[slot], generations[slot], &records[slot]) {
                            close(socket); exit(7);
                        }
                        used[slot] = 0;
                    }
                }
                slot += 1;
            }
            // A busy keyboard or mouse can keep poll() returning forever.
            // Periodic scans ensure a newly attached device is still found.
            discovery_cycles = discovery_cycles.saturating_add(1);
            if discovery_cycles >= 64 {
                if !discover_and_announce(socket, &mut fds, &mut generations) {
                    close(socket); exit(8);
                }
                discovery_cycles = 0;
            }
        }
    }
}

core::arch::global_asm!(
    ".section .text.start, \"ax\"",
    ".globl _start",
    "_start:",
    "xor ebp, ebp",
    "and rsp, -16",
    "call zik_inputd_main",
    "ud2",
);

#[panic_handler]
fn panic(_: &PanicInfo) -> ! { exit(127) }
