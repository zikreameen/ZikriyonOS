//! ZikD — ZikriyonOS ka apna display server + window manager ("Noor" design language).
//!
//! Sab kuch apna: framebuffer (/dev/fb0), evdev input (/dev/input/event*), compositor,
//! window frames, panel. Koi X11, Wayland, KDE, GTK nahi.
//!
//! Design "Noor": deep indigo canvas, amber (sona) accents, angular (cut-corner) window
//! frames, left vertical rail with the Z emblem, floating top pill with the clock.

use crate::fb::*;
use crate::shell::PathBuf;
use crate::sys::*;

const BG_TOP: (u8, u8, u8) = (14, 12, 28);
const BG_BOT: (u8, u8, u8) = (6, 6, 14);
const AMBER: (u8, u8, u8) = (245, 179, 66);
const INDIGO: (u8, u8, u8) = (96, 108, 255);
const TEXT: (u8, u8, u8) = (232, 232, 244);
const DIM: (u8, u8, u8) = (130, 132, 160);
const WIN_BG: (u8, u8, u8) = (20, 20, 36);
const WIN_TITLE: (u8, u8, u8) = (30, 30, 56);

struct Win {
    x: u32,
    y: u32,
    w: u32,
    h: u32,
    title: &'static str,
    body: &'static str,
}

static mut WINS: [Win; 3] = [
    Win { x: 150, y: 150, w: 430, h: 250, title: "zik-sh", body: "zikriyon@ZIKOS:~$ zikfetch\nZikriyonOS 4.1.0\nLinux 7.3.11-ZIKOS x86_64" },
    Win { x: 620, y: 210, w: 400, h: 200, title: "zos", body: "hello    1.0  installed\nsysinfo  1.0  installed\nmotd     1.0  -\nzikcalc  1.0  -" },
    Win { x: 400, y: 470, w: 380, h: 170, title: "system", body: "kernel  7.3.11-ZIKOS\nshell   zik-sh\nserver  ZikD\nwm      ZikWM (Noor)" },
];
static mut FOCUS: usize = 0;
static mut KFD: isize = -1;

/// Draw the Noor desktop: gradient canvas, left rail, top clock pill.
unsafe fn draw_desktop() {
    // vertical gradient in bands (fast enough)
    let mut y = 0u32;
    while y < FB_H {
        let t = (y * 255 / (FB_H - 1)) as u32;
        let r = (BG_TOP.0 as u32 * (255 - t) + BG_BOT.0 as u32 * t) / 255;
        let g = (BG_TOP.1 as u32 * (255 - t) + BG_BOT.1 as u32 * t) / 255;
        let b = (BG_TOP.2 as u32 * (255 - t) + BG_BOT.2 as u32 * t) / 255;
        fb_rect(0, y, FB_W, 1, r as u8, g as u8, b as u8);
        y += 1;
    }
    // faint Z emblem on the right
    fb_ppm(FB_W.saturating_sub(260), FB_H / 2 - 130, 3, "/usr/share/zikos/logo.ppm");

    // left rail (width 62)
    let rw = 62u32;
    fb_rect(0, 0, rw, FB_H, 16, 14, 32);
    fb_rect(rw, 0, 1, FB_H, 60, 56, 110);
    // the Z emblem at the top of the rail (logo scaled x1 is 80 -> crop by drawing 56 wide box)
    fb_rect(4, 10, 54, 54, 28, 24, 60);
    fb_text(14, 24, "Z", 4, AMBER.0, AMBER.1, AMBER.2);
    // rail items: one per window
    let items = [">", "#", "*"];
    let mut i = 0usize;
    while i < 3 {
        let iy = 90 + i as u32 * 62;
        let active = i == FOCUS;
        if active {
            fb_rect(0, iy, 4, 46, AMBER.0, AMBER.1, AMBER.2);
        }
        fb_rect(10, iy, 42, 42, if active { 40 } else { 24 }, if active { 34 } else { 22 }, if active { 78 } else { 44 });
        fb_text(26, iy + 13, items[i], 2, if active { AMBER.0 } else { DIM.0 }, if active { AMBER.1 } else { DIM.1 }, if active { AMBER.2 } else { DIM.2 });
        i += 1;
    }
    // floating top pill with the clock (centre)
    let t = realtime_secs();
    let secs = t.rem_euclid(86400);
    let hh = (secs / 3600) as u32 + 5; // IST
    let mm = ((secs % 3600) / 60) as u32;
    let hh = if hh >= 24 { hh - 24 } else { hh };
    let mut cb = [0u8; 16];
    cb[0] = b'0' + (hh / 10) as u8;
    cb[1] = b'0' + (hh % 10) as u8;
    cb[2] = b':';
    cb[3] = b'0' + (mm / 10) as u8;
    cb[4] = b'0' + (mm % 10) as u8;
    let clock = core::str::from_utf8(&cb[..5]).unwrap_or("--:--");
    let pw = 92u32;
    let px = (FB_W - pw) / 2;
    fb_rect(px, 10, pw, 28, 22, 20, 46);
    fb_rect(px, 37, pw, 1, AMBER.0, AMBER.1, AMBER.2);
    fb_text(px + 16, 20, clock, 1, TEXT.0, TEXT.1, TEXT.2);
}

/// Angular window frame: cut top-right corner, amber title tab, focus border.
unsafe fn draw_window(w: &Win, focused: bool) {
    let cut = 16u32;
    // shadow
    fb_rect(w.x + 6, w.y + 8, w.w, w.h, 4, 4, 10);
    // body
    fb_rect(w.x, w.y, w.w, w.h, WIN_BG.0, WIN_BG.1, WIN_BG.2);
    // cut the top-right corner (paint background wedge)
    let mut k = 0u32;
    while k < cut {
        fb_rect(w.x + w.w - cut + k, w.y, cut - k, 1, BG_BOT.0, BG_BOT.1, BG_BOT.2);
        k += 1;
    }
    // title bar
    fb_rect(w.x, w.y, w.w - cut, 30, WIN_TITLE.0, WIN_TITLE.1, WIN_TITLE.2);
    fb_text(w.x + 10, w.y + 11, w.title, 1, if focused { AMBER.0 } else { TEXT.0 }, if focused { AMBER.1 } else { TEXT.1 }, if focused { AMBER.2 } else { TEXT.2 });
    // border
    let bcol = if focused { AMBER } else { (52, 52, 88) };
    fb_rect(w.x, w.y, w.w - cut, 1, bcol.0, bcol.1, bcol.2);
    fb_rect(w.x, w.y, 1, w.h, bcol.0, bcol.1, bcol.2);
    fb_rect(w.x, w.y + w.h - 1, w.w, 1, bcol.0, bcol.1, bcol.2);
    fb_rect(w.x + w.w - 1, w.y + cut, 1, w.h - cut, bcol.0, bcol.1, bcol.2);
    // diagonal of the cut corner
    let mut k = 0u32;
    while k < cut {
        fb_put(w.x + w.w - cut + k, w.y + k, bcol.0, bcol.1, bcol.2);
        k += 1;
    }
    // body text (one line per \n)
    let mut ly = w.y + 42;
    let mut start = 0usize;
    let b = w.body.as_bytes();
    let mut i = 0usize;
    while i <= b.len() {
        if i == b.len() || b[i] == b'\n' {
            if let Ok(line) = core::str::from_utf8(&b[start..i]) {
                fb_text(w.x + 12, ly, line, 1, TEXT.0, TEXT.1, TEXT.2);
            }
            ly += 14;
            start = i + 1;
        }
        i += 1;
    }
    // focus dot
    fb_rect(w.x + w.w - 22, w.y + 9, 8, 8, bcol.0, bcol.1, bcol.2);
}

unsafe fn draw_all() {
    draw_desktop();
    let mut i = 0usize;
    while i < 3 {
        if i != FOCUS {
            let w = &WINS[i];
            draw_window(w, false);
        }
        i += 1;
    }
    let w = &WINS[FOCUS];
    draw_window(w, true);
    // status line (bottom-left)
    fb_text(72, FB_H - 18, "ZikD  ZikWM (Noor)   Tab: focus   arrows: move   q/Esc: quit", 1, DIM.0, DIM.1, DIM.2);
}

fn evdev_open() -> isize {
    // pick the keyboard: /sys/class/input/eventN/device/name contains "keyboard"
    let mut i = 0u8;
    while i < 8 {
        let mut np = PathBuf::from("/sys/class/input/event");
        let d = [b'0' + i];
        if let Ok(s) = core::str::from_utf8(&d) {
            np.push(s);
        }
        np.push("/device/name");
        let mut nb = [0u8; 128];
        let n = crate::shell::read_file(np.as_str(), &mut nb);
        if n > 0 {
            let name = core::str::from_utf8(&nb[..n as usize]).unwrap_or("");
            let lower_is_kbd = name.contains("keyboard") || name.contains("Keyboard") || name.contains("kbd");
            if lower_is_kbd {
                let mut p = PathBuf::from("/dev/input/event");
                if let Ok(s) = core::str::from_utf8(&d) {
                    p.push(s);
                }
                let fd = unsafe { openat(p.as_ptr(), O_RDONLY | O_NONBLOCK, 0) };
                if fd >= 0 {
                    return fd;
                }
            }
        }
        i += 1;
    }
    // fallback: first openable input device
    let mut i = 0u8;
    while i < 8 {
        let mut p = PathBuf::from("/dev/input/event");
        let d = [b'0' + i];
        if let Ok(s) = core::str::from_utf8(&d) {
            p.push(s);
        }
        let fd = unsafe { openat(p.as_ptr(), O_RDONLY | O_NONBLOCK, 0) };
        if fd >= 0 {
            return fd;
        }
        i += 1;
    }
    -1
}

/// Run the ZikD display server. Returns when the user presses q or Esc.
pub fn gui_run() {
    unsafe {
        if !fb_open() {
            crate::shell::put("gui: cannot open /dev/fb0 (boot with a VGA device)\n");
            return;
        }
        KFD = evdev_open();
        FOCUS = 0;
        draw_all();
        let mut ev = [0u8; 24];
        loop {
            if KFD >= 0 {
                let mut pf = [PollFd { fd: KFD as i32, events: 1, revents: 0 }];
                let pr = poll(pf.as_mut_ptr(), 1, 500);
                if pr > 0 && pf[0].revents & 1 != 0 {
                    loop {
                        let n = read(KFD, ev.as_mut_ptr(), 24);
                        if n < 24 {
                            break;
                        }
                        let etype = u16::from_le_bytes([ev[16], ev[17]]);
                        let code = u16::from_le_bytes([ev[18], ev[19]]);
                        let value = i32::from_le_bytes([ev[20], ev[21], ev[22], ev[23]]);
                        if etype == 1 && value == 1 {
                            let mut dirty = true;
                            match code {
                                1 | 16 => break,        // Esc or Q -> quit
                                15 => FOCUS = (FOCUS + 1) % 3, // Tab
                                103 => { // up: move the focused window up
                                    if WINS[FOCUS].y >= 20 { WINS[FOCUS].y -= 20; }
                                }
                                108 => { // down
                                    if WINS[FOCUS].y + WINS[FOCUS].h + 20 < FB_H { WINS[FOCUS].y += 20; }
                                }
                                105 => { // left
                                    if WINS[FOCUS].x >= 80 { WINS[FOCUS].x -= 20; }
                                }
                                106 => { // right
                                    if WINS[FOCUS].x + WINS[FOCUS].w + 20 < FB_W { WINS[FOCUS].x += 20; }
                                }
                                _ => dirty = false,
                            }
                            if dirty {
                                draw_all();
                            }
                        }
                    }
                }
            } else {
                // no input device: just show the desktop for a moment
                break;
            }
            // handle quit request
            if quit_requested() {
                break;
            }
        }
    }
}

static mut QUIT: bool = false;

fn quit_requested() -> bool {
    unsafe { QUIT }
}
