//! Framebuffer graphics for zik-sh — /dev/fb0 (fbdev) + an 8x8 bitmap font.
//!
//! Builtins: fb info | clear R G B | rect X Y W H R G B | text X Y TEXT |
//!           btext X Y TEXT (2x) | logo X Y SCALE | gui (desktop demo)

use crate::sys::*;

pub const FONT8X8: [u8; 95 * 8] = [
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x40, 0x40, 0x40, 0x40, 0x00, 0x40, 0x00,
    0x00, 0x50, 0x50, 0x00, 0x00, 0x00, 0x00, 0x00, 0x18, 0x28, 0x7c, 0x28, 0x7c, 0x30, 0x50, 0x00,
    0x00, 0x10, 0x7c, 0x50, 0x3c, 0x14, 0x7c, 0x10, 0x00, 0x74, 0x54, 0x78, 0x0f, 0x15, 0x17, 0x00,
    0x00, 0x38, 0x20, 0x30, 0x74, 0x58, 0x3c, 0x00, 0x00, 0x40, 0x40, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x20, 0x40, 0x40, 0x40, 0x40, 0x40, 0x20, 0x00, 0x40, 0x20, 0x20, 0x20, 0x20, 0x20, 0x40, 0x00,
    0x00, 0xa8, 0x70, 0x70, 0xa8, 0x00, 0x00, 0x00, 0x00, 0x00, 0x10, 0x10, 0x7c, 0x10, 0x10, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x40, 0x40, 0x00, 0x00, 0x00, 0x00, 0x60, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x40, 0x00, 0x00, 0x20, 0x20, 0x40, 0x40, 0x40, 0x80, 0x80,
    0x00, 0x30, 0x48, 0x48, 0x48, 0x48, 0x30, 0x00, 0x00, 0x60, 0x20, 0x20, 0x20, 0x20, 0x70, 0x00,
    0x00, 0x70, 0x08, 0x08, 0x10, 0x20, 0x78, 0x00, 0x00, 0x70, 0x08, 0x08, 0x30, 0x08, 0x78, 0x00,
    0x00, 0x10, 0x30, 0x30, 0x50, 0x78, 0x10, 0x00, 0x00, 0x78, 0x40, 0x70, 0x08, 0x08, 0x70, 0x00,
    0x00, 0x38, 0x60, 0x40, 0x78, 0x48, 0x38, 0x00, 0x00, 0x78, 0x08, 0x10, 0x10, 0x10, 0x20, 0x00,
    0x00, 0x30, 0x48, 0x48, 0x30, 0x48, 0x78, 0x00, 0x00, 0x70, 0x48, 0x78, 0x08, 0x18, 0x70, 0x00,
    0x00, 0x00, 0x00, 0x40, 0x00, 0x00, 0x40, 0x00, 0x00, 0x00, 0x00, 0x40, 0x00, 0x00, 0x40, 0x40,
    0x00, 0x00, 0x04, 0x38, 0x78, 0x04, 0x00, 0x00, 0x00, 0x00, 0x00, 0x7c, 0x00, 0x7c, 0x00, 0x00,
    0x00, 0x00, 0x40, 0x38, 0x3c, 0x40, 0x00, 0x00, 0x00, 0x70, 0x10, 0x20, 0x20, 0x00, 0x20, 0x00,
    0x00, 0x1e, 0x23, 0x5d, 0x55, 0x5e, 0x20, 0x1c, 0x00, 0x20, 0x20, 0x50, 0x50, 0x70, 0x88, 0x00,
    0x00, 0x78, 0x48, 0x48, 0x70, 0x48, 0x78, 0x00, 0x00, 0x38, 0x64, 0x40, 0x40, 0x60, 0x3c, 0x00,
    0x00, 0x78, 0x44, 0x44, 0x44, 0x44, 0x78, 0x00, 0x00, 0x78, 0x40, 0x40, 0x78, 0x40, 0x78, 0x00,
    0x00, 0x70, 0x40, 0x40, 0x70, 0x40, 0x40, 0x00, 0x00, 0x38, 0x64, 0x4c, 0x44, 0x44, 0x38, 0x00,
    0x00, 0x48, 0x48, 0x48, 0x78, 0x48, 0x48, 0x00, 0x00, 0x40, 0x40, 0x40, 0x40, 0x40, 0x40, 0x00,
    0x00, 0x40, 0x40, 0x40, 0x40, 0x40, 0x40, 0x40, 0x00, 0x48, 0x50, 0x60, 0x70, 0x58, 0x4c, 0x00,
    0x00, 0x40, 0x40, 0x40, 0x40, 0x40, 0x78, 0x00, 0x00, 0x6c, 0x6c, 0x7c, 0x54, 0x54, 0x44, 0x00,
    0x00, 0x48, 0x68, 0x68, 0x58, 0x58, 0x48, 0x00, 0x00, 0x38, 0x44, 0x44, 0x44, 0x44, 0x38, 0x00,
    0x00, 0x78, 0x48, 0x78, 0x40, 0x40, 0x40, 0x00, 0x00, 0x38, 0x44, 0x44, 0x44, 0x44, 0x38, 0x08,
    0x00, 0x78, 0x48, 0x70, 0x58, 0x48, 0x44, 0x00, 0x00, 0x38, 0x40, 0x70, 0x18, 0x08, 0x78, 0x00,
    0x00, 0xf8, 0x20, 0x20, 0x20, 0x20, 0x20, 0x00, 0x00, 0x48, 0x48, 0x48, 0x48, 0x48, 0x30, 0x00,
    0x00, 0x88, 0x50, 0x50, 0x50, 0x20, 0x20, 0x00, 0x00, 0x92, 0xaa, 0x6c, 0x6c, 0x6c, 0x44, 0x00,
    0x00, 0xd8, 0x50, 0x20, 0x20, 0x50, 0x88, 0x00, 0x00, 0xd8, 0x50, 0x20, 0x20, 0x20, 0x20, 0x00,
    0x00, 0x7c, 0x08, 0x10, 0x30, 0x20, 0x7c, 0x00, 0x00, 0x60, 0x40, 0x40, 0x40, 0x40, 0x40, 0x60,
    0x00, 0x80, 0x80, 0x40, 0x40, 0x40, 0x20, 0x20, 0x00, 0x60, 0x20, 0x20, 0x20, 0x20, 0x20, 0x60,
    0x00, 0x10, 0x68, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x40, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x38, 0x78, 0x48, 0x78, 0x00,
    0x40, 0x40, 0x40, 0x70, 0x48, 0x48, 0x70, 0x00, 0x00, 0x00, 0x00, 0x30, 0x40, 0x40, 0x30, 0x00,
    0x08, 0x08, 0x08, 0x38, 0x48, 0x48, 0x38, 0x00, 0x00, 0x00, 0x00, 0x38, 0x78, 0x40, 0x38, 0x00,
    0x60, 0x40, 0x40, 0xe0, 0x40, 0x40, 0x40, 0x00, 0x00, 0x00, 0x00, 0x38, 0x48, 0x48, 0x38, 0x08,
    0x40, 0x40, 0x40, 0x78, 0x48, 0x48, 0x48, 0x00, 0x00, 0x40, 0x00, 0x40, 0x40, 0x40, 0x40, 0x00,
    0x00, 0x40, 0x00, 0x40, 0x40, 0x40, 0x40, 0x40, 0x40, 0x40, 0x40, 0x50, 0x60, 0x60, 0x50, 0x00,
    0x40, 0x40, 0x40, 0x40, 0x40, 0x40, 0x40, 0x00, 0x00, 0x00, 0x00, 0x7f, 0x49, 0x49, 0x49, 0x00,
    0x00, 0x00, 0x00, 0x78, 0x48, 0x48, 0x48, 0x00, 0x00, 0x00, 0x00, 0x30, 0x48, 0x48, 0x30, 0x00,
    0x00, 0x00, 0x00, 0x70, 0x48, 0x48, 0x70, 0x40, 0x00, 0x00, 0x00, 0x38, 0x48, 0x48, 0x38, 0x08,
    0x00, 0x00, 0x00, 0x70, 0x40, 0x40, 0x40, 0x00, 0x00, 0x00, 0x00, 0x70, 0x60, 0x10, 0x70, 0x00,
    0x00, 0x00, 0x40, 0xe0, 0x40, 0x40, 0x60, 0x00, 0x00, 0x00, 0x00, 0x48, 0x48, 0x48, 0x78, 0x00,
    0x00, 0x00, 0x00, 0x90, 0x60, 0x60, 0x60, 0x00, 0x00, 0x00, 0x00, 0xb4, 0xb4, 0x48, 0x48, 0x00,
    0x00, 0x00, 0x00, 0xf0, 0x60, 0x60, 0xf0, 0x00, 0x00, 0x00, 0x00, 0x48, 0x30, 0x30, 0x20, 0x20,
    0x00, 0x00, 0x00, 0x78, 0x10, 0x30, 0x78, 0x00, 0x00, 0x30, 0x20, 0x20, 0x40, 0x20, 0x20, 0x30,
    0x00, 0x40, 0x40, 0x40, 0x40, 0x40, 0x40, 0x40, 0x00, 0x60, 0x20, 0x20, 0x10, 0x20, 0x20, 0x60,
    0x00, 0x00, 0x00, 0x70, 0x1c, 0x00, 0x00, 0x00,
];

pub static mut FB: *mut u8 = core::ptr::null_mut();
/// When set, fb_put draws into this buffer (double buffering) instead of FB.
pub static mut FB_TARGET: *mut u8 = core::ptr::null_mut();
pub static mut FB_W: u32 = 0;
pub static mut FB_H: u32 = 0;
pub static mut FB_BPP: u32 = 0;
pub static mut FB_STRIDE: u32 = 0;
pub static mut FB_LEN: usize = 0;
/// Active off-screen target geometry. A null FB_TARGET means direct scanout.
pub static mut FB_TARGET_WIDTH: u32 = 0;
pub static mut FB_TARGET_HEIGHT: u32 = 0;
pub static mut FB_TARGET_STRIDE: u32 = 0;
pub static mut FB_TARGET_BPP: u32 = 0;
pub static mut FB_TARGET_LEN: usize = 0;
pub static mut FB_TARGET_ORIGIN_X: u32 = 0;
pub static mut FB_TARGET_ORIGIN_Y: u32 = 0;
pub static mut FB_CLIP_ENABLED: bool = false;
pub static mut FB_CLIP_X: u32 = 0;
pub static mut FB_CLIP_Y: u32 = 0;
pub static mut FB_CLIP_W: u32 = 0;
pub static mut FB_CLIP_H: u32 = 0;

pub unsafe fn fb_target_set(
    buffer: *mut u8,
    width: u32,
    height: u32,
    stride: u32,
    bpp: u32,
    len: usize,
    origin_x: u32,
    origin_y: u32,
) {
    FB_TARGET = buffer;
    FB_TARGET_WIDTH = width;
    FB_TARGET_HEIGHT = height;
    FB_TARGET_STRIDE = stride;
    FB_TARGET_BPP = bpp;
    FB_TARGET_LEN = len;
    FB_TARGET_ORIGIN_X = origin_x;
    FB_TARGET_ORIGIN_Y = origin_y;
}

pub unsafe fn fb_clip_set(x: u32, y: u32, width: u32, height: u32) {
    FB_CLIP_X = x.min(FB_W);
    FB_CLIP_Y = y.min(FB_H);
    FB_CLIP_W = x.saturating_add(width).min(FB_W).saturating_sub(FB_CLIP_X);
    FB_CLIP_H = y.saturating_add(height).min(FB_H).saturating_sub(FB_CLIP_Y);
    FB_CLIP_ENABLED = true;
}

pub unsafe fn fb_clip_clear() {
    FB_CLIP_ENABLED = false;
    FB_CLIP_X = 0;
    FB_CLIP_Y = 0;
    FB_CLIP_W = 0;
    FB_CLIP_H = 0;
}

pub unsafe fn fb_target_reset() {
    FB_TARGET = core::ptr::null_mut();
    FB_TARGET_WIDTH = 0;
    FB_TARGET_HEIGHT = 0;
    FB_TARGET_STRIDE = 0;
    FB_TARGET_BPP = 0;
    FB_TARGET_LEN = 0;
    FB_TARGET_ORIGIN_X = 0;
    FB_TARGET_ORIGIN_Y = 0;
}

/// Validate a fbdev mode before mapping or writing to its scanout memory.
/// Returns the effective line stride, including a checked fallback when fbdev
/// reports zero. Only pixel formats implemented by fb_put are accepted.
pub fn validated_fb_stride(
    width: u32,
    height: u32,
    bits_per_pixel: u32,
    reported_stride: u32,
    memory_len: usize,
) -> Option<u32> {
    if width == 0 || height == 0 || memory_len == 0
        || (bits_per_pixel != 16 && bits_per_pixel != 24 && bits_per_pixel != 32)
    {
        return None;
    }
    let bytes_per_pixel = bits_per_pixel / 8;
    let row_bytes = width.checked_mul(bytes_per_pixel)?;
    let stride = if reported_stride == 0 { row_bytes } else { reported_stride };
    if stride < row_bytes {
        return None;
    }
    let last_row = (height as usize - 1).checked_mul(stride as usize)?;
    let required_len = last_row.checked_add(row_bytes as usize)?;
    if required_len > memory_len {
        return None;
    }
    Some(stride)
}

/// Accept only channel layouts implemented by fb_put: BGR byte order for
/// 24/32-bpp scanout and RGB565 for 16-bpp scanout. Unknown layouts are rejected
/// rather than silently producing swapped or corrupted colors.
pub fn fbdev_layout_supported(
    bits_per_pixel: u32,
    red_offset: u32,
    red_length: u32,
    red_msb_right: u32,
    green_offset: u32,
    green_length: u32,
    green_msb_right: u32,
    blue_offset: u32,
    blue_length: u32,
    blue_msb_right: u32,
) -> bool {
    if red_msb_right != 0 || green_msb_right != 0 || blue_msb_right != 0 {
        return false;
    }
    match bits_per_pixel {
        16 => (red_offset, red_length, green_offset, green_length, blue_offset, blue_length)
            == (11, 5, 5, 6, 0, 5),
        24 | 32 => (red_offset, red_length, green_offset, green_length, blue_offset, blue_length)
            == (16, 8, 8, 8, 0, 8),
        _ => false,
    }
}

pub unsafe fn fb_open() -> bool {
    if !FB.is_null() {
        return true;
    }
    let fd = openat(b"/dev/fb0\0".as_ptr(), O_RDWR, 0);
    if fd < 0 {
        return false;
    }
    let mut vi = [0u8; 160];
    if ioctl(fd, 0x4600, vi.as_mut_ptr() as usize) < 0 {
        close(fd);
        return false;
    }
    let xres = u32::from_le_bytes([vi[0], vi[1], vi[2], vi[3]]);
    let yres = u32::from_le_bytes([vi[4], vi[5], vi[6], vi[7]]);
    let bpp = u32::from_le_bytes([vi[24], vi[25], vi[26], vi[27]]);
    let red_offset = u32::from_le_bytes([vi[32], vi[33], vi[34], vi[35]]);
    let red_length = u32::from_le_bytes([vi[36], vi[37], vi[38], vi[39]]);
    let red_msb_right = u32::from_le_bytes([vi[40], vi[41], vi[42], vi[43]]);
    let green_offset = u32::from_le_bytes([vi[44], vi[45], vi[46], vi[47]]);
    let green_length = u32::from_le_bytes([vi[48], vi[49], vi[50], vi[51]]);
    let green_msb_right = u32::from_le_bytes([vi[52], vi[53], vi[54], vi[55]]);
    let blue_offset = u32::from_le_bytes([vi[56], vi[57], vi[58], vi[59]]);
    let blue_length = u32::from_le_bytes([vi[60], vi[61], vi[62], vi[63]]);
    let blue_msb_right = u32::from_le_bytes([vi[64], vi[65], vi[66], vi[67]]);
    if !fbdev_layout_supported(
        bpp,
        red_offset, red_length, red_msb_right,
        green_offset, green_length, green_msb_right,
        blue_offset, blue_length, blue_msb_right,
    ) {
        close(fd);
        return false;
    }
    let mut fi = [0u8; 160];
    if ioctl(fd, 0x4602, fi.as_mut_ptr() as usize) < 0 {
        close(fd);
        return false;
    }
    let smem_len = u32::from_le_bytes([fi[24], fi[25], fi[26], fi[27]]) as usize;
    let line_len = u32::from_le_bytes([fi[48], fi[49], fi[50], fi[51]]);
    let Some(stride) = validated_fb_stride(xres, yres, bpp, line_len, smem_len) else {
        close(fd);
        return false;
    };
    let p = mmap(0, smem_len, 3, 1, fd, 0); // PROT_READ|PROT_WRITE, MAP_SHARED
    close(fd);
    if p < 0 && p > -4096 {
        return false;
    }
    FB = p as *mut u8;
    FB_W = xres;
    FB_H = yres;
    FB_BPP = bpp;
    FB_STRIDE = stride;
    FB_LEN = smem_len;
    true
}

pub unsafe fn fb_put(x: u32, y: u32, r: u8, g: u8, b: u8) {
    if FB_CLIP_ENABLED
        && (x < FB_CLIP_X || y < FB_CLIP_Y
            || x >= FB_CLIP_X.saturating_add(FB_CLIP_W)
            || y >= FB_CLIP_Y.saturating_add(FB_CLIP_H))
    {
        return;
    }
    if !FB_TARGET.is_null() {
        if x < FB_TARGET_ORIGIN_X || y < FB_TARGET_ORIGIN_Y {
            return;
        }
        let tx = x - FB_TARGET_ORIGIN_X;
        let ty = y - FB_TARGET_ORIGIN_Y;
        if tx >= FB_TARGET_WIDTH || ty >= FB_TARGET_HEIGHT {
            return;
        }
        let bytes = FB_TARGET_BPP / 8;
        let off = (ty as usize)
            .saturating_mul(FB_TARGET_STRIDE as usize)
            .saturating_add((tx as usize).saturating_mul(bytes as usize));
        if bytes == 0 || off.saturating_add(bytes as usize) > FB_TARGET_LEN {
            return;
        }
        let p = FB_TARGET.add(off);
        if bytes == 4 {
            *p = b;
            *p.add(1) = g;
            *p.add(2) = r;
            *p.add(3) = 255;
        } else if bytes == 3 {
            *p = b;
            *p.add(1) = g;
            *p.add(2) = r;
        } else if bytes == 2 {
            let v = (((r as u16 >> 3) << 11) | ((g as u16 >> 2) << 5) | (b as u16 >> 3)) as u16;
            *(p as *mut u16) = v;
        }
        return;
    }

    if x >= FB_W || y >= FB_H || FB.is_null() {
        return;
    }
    let bytes = FB_BPP / 8;
    let off = (y as usize)
        .saturating_mul(FB_STRIDE as usize)
        .saturating_add((x as usize).saturating_mul(bytes as usize));
    if bytes == 0 || off.saturating_add(bytes as usize) > FB_LEN {
        return;
    }
    let p = FB.add(off);
    if bytes == 4 {
        *p = b;
        *p.add(1) = g;
        *p.add(2) = r;
        *p.add(3) = 255;
    } else if bytes == 3 {
        *p = b;
        *p.add(1) = g;
        *p.add(2) = r;
    } else if bytes == 2 {
        let v = (((r as u16 >> 3) << 11) | ((g as u16 >> 2) << 5) | (b as u16 >> 3)) as u16;
        *(p as *mut u16) = v;
    }
}

/// Blit a tightly packed B, G, R, X source through the active framebuffer target.
/// Packed 32-bpp output is copied directly; other supported modes use fb_put, which
/// handles conversion, scanline padding, and framebuffer-length bounds.
pub unsafe fn fb_blit_bgrx(src: *const u8, width: u32, height: u32) -> bool {
    if src.is_null() || width == 0 || height == 0 || width > FB_W || height > FB_H {
        return false;
    }
    if FB_BPP != 16 && FB_BPP != 24 && FB_BPP != 32 {
        return false;
    }

    let Some(src_stride) = (width as usize).checked_mul(4) else {
        return false;
    };
    let Some(src_len) = src_stride.checked_mul(height as usize) else {
        return false;
    };
    let bytes_per_pixel = (FB_BPP / 8) as usize;
    let Some(row_bytes) = (width as usize).checked_mul(bytes_per_pixel) else {
        return false;
    };
    if (FB_STRIDE as usize) < row_bytes {
        return false;
    }
    let Some(last_row) = (height as usize - 1).checked_mul(FB_STRIDE as usize) else {
        return false;
    };
    let Some(required_len) = last_row.checked_add(row_bytes) else {
        return false;
    };
    if required_len > FB_LEN {
        return false;
    }

    let dst = if FB_TARGET.is_null() { FB } else { FB_TARGET };
    if dst.is_null() {
        return false;
    }

    if !FB_CLIP_ENABLED && FB_BPP == 32 && FB_W == width && FB_STRIDE as usize == src_stride && FB_LEN >= src_len {
        core::ptr::copy_nonoverlapping(src, dst, src_len);
        return true;
    }

    let x_start = if FB_CLIP_ENABLED { FB_CLIP_X.min(width) } else { 0 };
    let y_start = if FB_CLIP_ENABLED { FB_CLIP_Y.min(height) } else { 0 };
    let x_end = if FB_CLIP_ENABLED {
        FB_CLIP_X.saturating_add(FB_CLIP_W).min(width)
    } else {
        width
    };
    let y_end = if FB_CLIP_ENABLED {
        FB_CLIP_Y.saturating_add(FB_CLIP_H).min(height)
    } else {
        height
    };
    let mut y = y_start;
    while y < y_end {
        let mut x = x_start;
        while x < x_end {
            let pixel = src.add(y as usize * src_stride + x as usize * 4);
            fb_put(x, y, *pixel.add(2), *pixel.add(1), *pixel);
            x += 1;
        }
        y += 1;
    }
    true
}

/// Composite a transparent BGRA32 window surface into the currently selected target.
pub unsafe fn fb_blit_surface(
    src: *const u8,
    src_stride: u32,
    width: u32,
    height: u32,
    dst_x: u32,
    dst_y: u32,
) -> bool {
    if src.is_null() || FB_TARGET.is_null() || width == 0 || height == 0
        || (src_stride as usize) < (width as usize).saturating_mul(4)
    {
        return false;
    }
    let x_start = if FB_CLIP_ENABLED { FB_CLIP_X.saturating_sub(dst_x).min(width) } else { 0 };
    let y_start = if FB_CLIP_ENABLED { FB_CLIP_Y.saturating_sub(dst_y).min(height) } else { 0 };
    let x_end = if FB_CLIP_ENABLED {
        FB_CLIP_X.saturating_add(FB_CLIP_W).saturating_sub(dst_x).min(width)
    } else {
        width
    };
    let y_end = if FB_CLIP_ENABLED {
        FB_CLIP_Y.saturating_add(FB_CLIP_H).saturating_sub(dst_y).min(height)
    } else {
        height
    };
    let mut y = y_start;
    while y < y_end {
        let mut x = x_start;
        while x < x_end {
            let off = (y as usize)
                .saturating_mul(src_stride as usize)
                .saturating_add((x as usize).saturating_mul(4));
            let pixel = src.add(off);
            if *pixel.add(3) != 0 {
                fb_put(
                    dst_x.saturating_add(x),
                    dst_y.saturating_add(y),
                    *pixel.add(2),
                    *pixel.add(1),
                    *pixel,
                );
            }
            x += 1;
        }
        y += 1;
    }
    true
}

pub unsafe fn fb_flush_rect(x: u32, y: u32, width: u32, height: u32) -> bool {
    if FB.is_null() || FB_TARGET.is_null()
        || FB_TARGET_ORIGIN_X != 0 || FB_TARGET_ORIGIN_Y != 0
        || FB_TARGET_BPP != FB_BPP || FB_TARGET_STRIDE != FB_STRIDE
    {
        return false;
    }
    let x0 = x.min(FB_W);
    let y0 = y.min(FB_H);
    let x1 = x.saturating_add(width).min(FB_W);
    let y1 = y.saturating_add(height).min(FB_H);
    if x1 <= x0 || y1 <= y0 {
        return true;
    }
    let bytes = (FB_BPP / 8) as usize;
    let row_bytes = (x1 - x0) as usize * bytes;
    let mut row = y0;
    while row < y1 {
        let off = (row as usize)
            .saturating_mul(FB_STRIDE as usize)
            .saturating_add((x0 as usize).saturating_mul(bytes));
        if off.saturating_add(row_bytes) > FB_LEN
            || off.saturating_add(row_bytes) > FB_TARGET_LEN
        {
            return false;
        }
        core::ptr::copy_nonoverlapping(FB_TARGET.add(off), FB.add(off), row_bytes);
        row += 1;
    }
    true
}

pub unsafe fn fb_fill(r: u8, g: u8, b: u8) {
    let mut y = 0;
    while y < FB_H {
        let mut x = 0;
        while x < FB_W {
            fb_put(x, y, r, g, b);
            x += 1;
        }
        y += 1;
    }
}

pub unsafe fn fb_rect(x: u32, y: u32, w: u32, h: u32, r: u8, g: u8, b: u8) {
    let mut x0 = x;
    let mut y0 = y;
    let mut x1 = x.saturating_add(w);
    let mut y1 = y.saturating_add(h);
    if FB_CLIP_ENABLED {
        x0 = x0.max(FB_CLIP_X);
        y0 = y0.max(FB_CLIP_Y);
        x1 = x1.min(FB_CLIP_X.saturating_add(FB_CLIP_W));
        y1 = y1.min(FB_CLIP_Y.saturating_add(FB_CLIP_H));
    }
    if x1 <= x0 || y1 <= y0 {
        return;
    }
    let mut py = y0;
    while py < y1 {
        let mut px = x0;
        while px < x1 {
            fb_put(px, py, r, g, b);
            px += 1;
        }
        py += 1;
    }
}

pub unsafe fn fb_char(x: u32, y: u32, ch: u8, scale: u32, r: u8, g: u8, b: u8) {
    if ch < 32 || ch > 126 {
        return;
    }
    let idx = (ch - 32) as usize * 8;
    let mut row = 0u32;
    while row < 8 {
        let bits = FONT8X8[idx + row as usize];
        let mut col = 0u32;
        while col < 8 {
            if bits & (0x80 >> col) != 0 {
                fb_rect(x + col * scale, y + row * scale, scale, scale, r, g, b);
            }
            col += 1;
        }
        row += 1;
    }
}

/// Integer DPI/font boost (1 = normal, 2 = double). Set from /etc/zikrc: fontscale 2
pub static mut FONT_BOOST: u32 = 1;

pub unsafe fn fb_text(x: u32, y: u32, s: &str, scale: u32, r: u8, g: u8, b: u8) {
    let sc = if FONT_BOOST > 1 { scale * FONT_BOOST } else { scale };
    let mut cx = x;
    for &ch in s.as_bytes() {
        fb_char(cx, y, ch, sc, r, g, b);
        cx += 8 * sc;
    }
}

/// Draw an 80x80 P3 PPM (the ZikriyonOS logo) scaled by SCALE at (X, Y).
static mut PPM_CACHE: [u8; 65536] = [0; 65536];
static mut PPM_CACHE_N: usize = 0;
static mut PPM_CACHE_LOGO: bool = false;

pub unsafe fn fb_ppm(x: u32, y: u32, scale: u32, path: &str) -> bool {
    fb_ppm_inner(x, y, scale, path, false)
}

/// Draw a PPM while leaving black and near-black pixels untouched.
pub unsafe fn fb_ppm_transparent_black(x: u32, y: u32, scale: u32, path: &str) -> bool {
    fb_ppm_inner(x, y, scale, path, true)
}

unsafe fn fb_ppm_inner(x: u32, y: u32, scale: u32, path: &str, key_black: bool) -> bool {
    let mut buf = [0u8; 65536];
    let n: isize;
    if path == "/usr/share/zikos/logo.ppm" {
        // cache the OS logo (read from disk once, then reuse)
        if !PPM_CACHE_LOGO || PPM_CACHE_N == 0 {
            let r = crate::shell::read_file(path, &mut PPM_CACHE);
            if r <= 0 {
                return false;
            }
            PPM_CACHE_N = r as usize;
            PPM_CACHE_LOGO = true;
        }
        buf[..PPM_CACHE_N].copy_from_slice(&PPM_CACHE[..PPM_CACHE_N]);
        n = PPM_CACHE_N as isize;
    } else {
        n = crate::shell::read_file(path, &mut buf);
    }
    if n <= 0 {
        return false;
    }
    let text = match core::str::from_utf8(&buf[..n as usize]) {
        Ok(t) => t,
        Err(_) => return false,
    };
    let mut toks = text.split_whitespace();
    let _magic = toks.next();
    let w: u32 = toks.next().and_then(|t| t.parse().ok()).unwrap_or(0);
    let h: u32 = toks.next().and_then(|t| t.parse().ok()).unwrap_or(0);
    let _max = toks.next();
    if w == 0 || h == 0 || w > 256 || h > 256 {
        return false;
    }
    let mut py = 0u32;
    while py < h {
        let mut px = 0u32;
        while px < w {
            let r: u8 = toks.next().and_then(|t| t.parse().ok()).unwrap_or(0);
            let g: u8 = toks.next().and_then(|t| t.parse().ok()).unwrap_or(0);
            let b: u8 = toks.next().and_then(|t| t.parse().ok()).unwrap_or(0);
            if !key_black || r > 20 || g > 20 || b > 20 {
                fb_rect(x + px * scale, y + py * scale, scale, scale, r, g, b);
            }
            px += 1;
        }
        py += 1;
    }
    true
}

/// The ZikriyonOS "desktop" demo: dark background, logo, title, panel.
pub unsafe fn fb_gui() {
    fb_fill(10, 10, 18);
    // subtle band at the top
    fb_rect(0, 0, FB_W, 3, 60, 90, 220);
    // logo (80x80) centred, scaled to fit
    let scale = if FB_W >= 1024 { 4 } else { 3 };
    let lw = 80 * scale;
    let lx = if FB_W > lw { (FB_W - lw) / 2 } else { 0 };
    let ly = if FB_H > 400 { 80 } else { 40 };
    if !fb_ppm(lx, ly, scale, "/usr/share/zikos/logo.ppm") {
        // fallback: a big Z
        fb_text(lx + lw / 3, ly + lw / 4, "Z", scale * 4, 120, 140, 255);
    }
    fb_text(lx, ly + lw + 16, "ZikriyonOS", scale, 235, 235, 255);
    fb_text(lx, ly + lw + 16 + 10 * scale, "Terminal Edition 4.0.0", 1, 150, 160, 200);
    // bottom panel
    let ph = 30u32;
    if FB_H > ph {
        fb_rect(0, FB_H - ph, FB_W, ph, 24, 26, 40);
        fb_text(8, FB_H - ph + 10, "ZikriyonOS   zik-sh   zos", 1, 220, 220, 240);
        fb_text(FB_W.saturating_sub(130), FB_H - ph + 10, "zikriyon@ZIKOS", 1, 140, 160, 220);
    }
}
