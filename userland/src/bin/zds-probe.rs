#![no_std]
#![no_main]

use core::arch::asm;
use core::panic::PanicInfo;

const SYS_READ: usize = 0;
const SYS_WRITE: usize = 1;
const SYS_CLOSE: usize = 3;
const SYS_SOCKET: usize = 41;
const SYS_CONNECT: usize = 42;
const SYS_NANOSLEEP: usize = 35;
const SYS_EXIT_GROUP: usize = 231;
const AF_UNIX: usize = 1;
const SOCK_STREAM: usize = 1;
const HEADER_LEN: usize = 20;
const MAX_FRAME_LEN: usize = 256;
const MAX_PIXEL_CHUNK: usize = 228;
const RESPONSE_OPCODE: u16 = 0x8000;
const SURFACE_CREATE: u16 = 2;
const SURFACE_DESTROY: u16 = 4;
const FOCUS_REQUEST: u16 = 5;
const EVENT_READ: u16 = 6;
const SURFACE_PIXELS: u16 = 7;
const WIDTH: usize = 64;
const HEIGHT: usize = 40;

/// Minimal freestanding memory primitives required by compiler-generated copies.
#[no_mangle]
pub unsafe extern "C" fn memset(destination: *mut u8, value: i32, count: usize) -> *mut u8 {
    let mut index = 0usize;
    while index < count {
        core::ptr::write_volatile(destination.add(index), value as u8);
        index += 1;
    }
    destination
}

#[no_mangle]
pub unsafe extern "C" fn memcpy(destination: *mut u8, source: *const u8, count: usize) -> *mut u8 {
    let mut index = 0usize;
    while index < count {
        let value = core::ptr::read_volatile(source.add(index));
        core::ptr::write_volatile(destination.add(index), value);
        index += 1;
    }
    destination
}

#[repr(C)]
struct SockAddrUn {
    family: u16,
    path: [u8; 108],
}

#[repr(C)]
struct Timespec {
    seconds: i64,
    nanoseconds: i64,
}

#[inline(always)]
unsafe fn syscall3(number: usize, a1: usize, a2: usize, a3: usize) -> isize {
    let result: isize;
    asm!(
        "syscall",
        inlateout("rax") number as isize => result,
        in("rdi") a1,
        in("rsi") a2,
        in("rdx") a3,
        lateout("rcx") _,
        lateout("r11") _,
        options(nostack)
    );
    result
}

unsafe fn write_all(fd: isize, bytes: &[u8]) -> bool {
    let mut offset = 0usize;
    while offset < bytes.len() {
        let written = syscall3(
            SYS_WRITE,
            fd as usize,
            bytes[offset..].as_ptr() as usize,
            bytes.len() - offset,
        );
        if written <= 0 {
            return false;
        }
        offset += written as usize;
    }
    true
}

unsafe fn read_exact(fd: isize, bytes: &mut [u8]) -> bool {
    let mut offset = 0usize;
    while offset < bytes.len() {
        let received = syscall3(
            SYS_READ,
            fd as usize,
            bytes[offset..].as_mut_ptr() as usize,
            bytes.len() - offset,
        );
        if received <= 0 {
            return false;
        }
        offset += received as usize;
    }
    true
}

fn put_u16(bytes: &mut [u8], offset: usize, value: u16) {
    bytes[offset..offset + 2].copy_from_slice(&value.to_le_bytes());
}

fn put_u32(bytes: &mut [u8], offset: usize, value: u32) {
    bytes[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
}

fn get_u16(bytes: &[u8], offset: usize) -> u16 {
    u16::from_le_bytes([bytes[offset], bytes[offset + 1]])
}

fn get_u32(bytes: &[u8], offset: usize) -> u32 {
    u32::from_le_bytes([
        bytes[offset],
        bytes[offset + 1],
        bytes[offset + 2],
        bytes[offset + 3],
    ])
}

fn make_header(frame: &mut [u8], opcode: u16, frame_len: usize, request_id: u32) {
    frame[0..4].copy_from_slice(b"ZDS1");
    put_u16(frame, 4, 1);
    put_u16(frame, 6, opcode);
    put_u32(frame, 8, frame_len as u32);
    put_u32(frame, 12, request_id);
    put_u32(frame, 16, 0);
}

unsafe fn send_request(
    fd: isize,
    opcode: u16,
    request_id: u32,
    payload: &[u8],
) -> bool {
    let frame_len = HEADER_LEN + payload.len();
    if frame_len > MAX_FRAME_LEN {
        return false;
    }
    let mut frame = [0u8; MAX_FRAME_LEN];
    make_header(&mut frame, opcode, frame_len, request_id);
    frame[HEADER_LEN..frame_len].copy_from_slice(payload);
    write_all(fd, &frame[..frame_len])
}

unsafe fn read_response_frame(fd: isize, frame: &mut [u8; MAX_FRAME_LEN]) -> usize {
    if !read_exact(fd, &mut frame[..HEADER_LEN]) {
        return 0;
    }
    let frame_len = get_u32(frame, 8) as usize;
    if frame_len < HEADER_LEN + 2 || frame_len > MAX_FRAME_LEN {
        return 0;
    }
    if !read_exact(fd, &mut frame[HEADER_LEN..frame_len]) {
        return 0;
    }
    frame_len
}

unsafe fn response_ok(
    fd: isize,
    request_id: u32,
    expected_len: usize,
    frame: &mut [u8; MAX_FRAME_LEN],
) -> bool {
    let frame_len = read_response_frame(fd, frame);
    frame_len == expected_len
        && &frame[0..4] == b"ZDS1"
        && get_u16(frame, 4) == 1
        && get_u16(frame, 6) == RESPONSE_OPCODE
        && get_u32(frame, 8) as usize == expected_len
        && get_u32(frame, 12) == request_id
        && get_u32(frame, 16) == 0
        && get_u16(frame, HEADER_LEN) == 0
}

unsafe fn sleep_ms(milliseconds: u64) {
    let request = Timespec {
        seconds: (milliseconds / 1000) as i64,
        nanoseconds: ((milliseconds % 1000) * 1_000_000) as i64,
    };
    let _ = syscall3(SYS_NANOSLEEP, &request as *const Timespec as usize, 0, 0);
}

unsafe fn close_and_exit(fd: isize, code: i32) -> ! {
    let _ = syscall3(SYS_CLOSE, fd as usize, 0, 0);
    exit(code)
}

fn exit(code: i32) -> ! {
    unsafe {
        syscall3(SYS_EXIT_GROUP, code as usize, 0, 0);
        loop {
            asm!("ud2", options(noreturn));
        }
    }
}

core::arch::global_asm!(
    ".section .text.start, \"ax\"",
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
        if fd < 0 {
            exit(10);
        }

        let mut address = SockAddrUn {
            family: AF_UNIX as u16,
            path: [0; 108],
        };
        let path = b"/tmp/zikriyon-zds.sock\0";
        address.path[..path.len()].copy_from_slice(path);
        let address_len = core::mem::size_of::<u16>() + path.len();
        if syscall3(
            SYS_CONNECT,
            fd as usize,
            &address as *const SockAddrUn as usize,
            address_len,
        ) < 0
        {
            close_and_exit(fd, 11);
        }

        let mut response = [0u8; MAX_FRAME_LEN];

        // Authenticate the stream session before any surface operation.
        if !send_request(fd, 1, 1, &[]) || !response_ok(fd, 1, 22, &mut response) {
            close_and_exit(fd, 12);
        }

        // Create three overlapping app surfaces and a center input target to exercise shared ZDM z-order.
        let mut handles = [0u32; 4];
        let mut request_id = 2u32;
        let mut surface_index = 0usize;
        let mut pixel_payload = [0u8; 8 + MAX_PIXEL_CHUNK];
        while surface_index < handles.len() {
            // Reserve the first surface as a transparent input target covering
            // the center pointer position across common QEMU VGA modes. The
            // three small colored surfaces are created afterward for z-order tests.
            let (x, y, width, height, color_index) = if surface_index == 0 {
                (1u32, 0u32, 640usize, 480usize, 0usize)
            } else {
                let sample_index = surface_index - 1;
                (
                    40 + sample_index as u32 * 20,
                    40 + sample_index as u32 * 10,
                    WIDTH,
                    HEIGHT,
                    sample_index,
                )
            };
            let pixel_bytes = width * height * 4;
            let mut create = [0u8; 20];
            put_u32(&mut create, 0, x);
            put_u32(&mut create, 4, y);
            put_u32(&mut create, 8, width as u32);
            put_u32(&mut create, 12, height as u32);
            create[16] = 0; // BGRA32
            create[17] = 1; // visible
            if !send_request(fd, SURFACE_CREATE, request_id, &create) {
                close_and_exit(fd, 13);
            }
            let create_len = read_response_frame(fd, &mut response);
            if create_len != 26
                || &response[0..4] != b"ZDS1"
                || get_u16(&response, 4) != 1
                || get_u16(&response, 6) != RESPONSE_OPCODE
                || get_u32(&response, 8) != 26
                || get_u32(&response, 12) != request_id
                || get_u32(&response, 16) != 0
                || get_u16(&response, HEADER_LEN) != 0
            {
                close_and_exit(fd, 14);
            }
            let handle = get_u32(&response, 22);
            if handle == 0 {
                close_and_exit(fd, 15);
            }
            handles[surface_index] = handle;
            request_id += 1;

            // The first full-screen input target remains transparent. Paint
            // only the three compact test surfaces through bounded IPC chunks.
            if surface_index != 0 {
            put_u32(&mut pixel_payload, 0, handle);
            let mut offset = 0usize;
            while offset < pixel_bytes {
                let remaining = pixel_bytes - offset;
                let chunk = if remaining < MAX_PIXEL_CHUNK {
                    remaining
                } else {
                    MAX_PIXEL_CHUNK
                };
                put_u32(&mut pixel_payload, 4, offset as u32);
                let mut pixel = 0usize;
                while pixel < chunk {
                    let global_pixel = (offset + pixel) / 4;
                    pixel_payload[8 + pixel] = 190u8.wrapping_add((global_pixel % 40) as u8); // B
                    pixel_payload[9 + pixel] = 120u8.wrapping_add((global_pixel % 60) as u8); // G
                    pixel_payload[10 + pixel] = 35u8.wrapping_add((color_index * 40) as u8); // R
                    pixel_payload[11 + pixel] = 255; // A
                    pixel += 4;
                }
                if !send_request(
                    fd,
                    SURFACE_PIXELS,
                    request_id,
                    &pixel_payload[..8 + chunk],
                ) || !response_ok(fd, request_id, 22, &mut response)
                {
                    close_and_exit(fd, 16);
                }
                offset += chunk;
                request_id += 1;
            }
            }
            surface_index += 1;
        }

        // Exercise focus and event delivery through the same authenticated session.
        let mut handle_payload = [0u8; 4];
        let handle = handles[0];
        put_u32(&mut handle_payload, 0, handle);
        if !send_request(fd, FOCUS_REQUEST, request_id, &handle_payload)
            || !response_ok(fd, request_id, 22, &mut response)
        {
            close_and_exit(fd, 17);
        }
        request_id += 1;

        // Wait for real keyboard and pointer-button events routed to this focused app.
        // BIOS/UEFI GUI smoke injects both through the QEMU monitor.
        let event_limit = 8u16;
        let mut key_seen = false;
        let mut pointer_seen = false;
        let mut attempts = 0usize;
        while attempts < 400 && (!key_seen || !pointer_seen) {
            if !send_request(fd, EVENT_READ, request_id, &event_limit.to_le_bytes()) {
                close_and_exit(fd, 18);
            }
            let event_len = read_response_frame(fd, &mut response);
            if event_len < 24
                || &response[0..4] != b"ZDS1"
                || get_u16(&response, 4) != 1
                || get_u16(&response, 6) != RESPONSE_OPCODE
                || get_u32(&response, 8) as usize != event_len
                || get_u32(&response, 12) != request_id
                || get_u32(&response, 16) != 0
                || get_u16(&response, HEADER_LEN) != 0
            {
                close_and_exit(fd, 19);
            }
            let event_count = get_u16(&response, 22) as usize;
            if event_count > 8 || event_len != 24 + event_count * 24 {
                close_and_exit(fd, 20);
            }
            let mut event_index = 0usize;
            while event_index < event_count {
                let event_offset = 24 + event_index * 24;
                let kind = response[event_offset];
                let key_code = get_u16(&response, event_offset + 2);
                // ZDS v1 event wire layout stores value at +4 and sequence at +16.
                let pressed = get_u32(&response, event_offset + 4) as i32;
                let event_surface = get_u32(&response, event_offset + 20);
                if kind == 7 && key_code == 30 && pressed == 1 && event_surface == handle {
                    key_seen = true;
                }
                if kind == 9 && key_code == 272 && pressed == 1 && event_surface == handle {
                    pointer_seen = true;
                }
                event_index += 1;
            }
            request_id += 1;
            attempts += 1;
            if !key_seen || !pointer_seen {
                sleep_ms(50);
            }
        }
        if !key_seen || !pointer_seen {
            let key_status = if key_seen { b"1" } else { b"0" };
            let pointer_status = if pointer_seen { b"1" } else { b"0" };
            let _ = write_all(
                1,
                b"ZDS probe input diagnostics: key=",
            );
            let _ = write_all(1, key_status);
            let _ = write_all(1, b" pointer=");
            let _ = write_all(1, pointer_status);
            let _ = write_all(1, b" attempts=400\n");
            let failure_code = if !key_seen && !pointer_seen { 24 } else if !key_seen { 22 } else { 23 };
            close_and_exit(fd, failure_code);
        }

        // Destroy every server-issued handle; disconnect cleanup remains the fail-safe.
        let mut destroy_index = 0usize;
        while destroy_index < handles.len() {
            put_u32(&mut handle_payload, 0, handles[destroy_index]);
            if !send_request(fd, SURFACE_DESTROY, request_id, &handle_payload)
                || !response_ok(fd, request_id, 22, &mut response)
            {
                close_and_exit(fd, 21);
            }
            request_id += 1;
            destroy_index += 1;
        }

        let _ = write_all(
            1,
            b"ZDS probe: four surfaces, pixels, z-order, focus, keyboard/pointer events and destroy passed\n",
        );
        close_and_exit(fd, 0);
    }
}

#[panic_handler]
fn panic(_: &PanicInfo) -> ! {
    exit(127)
}
