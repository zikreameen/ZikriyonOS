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

const BG_TOP: (u8, u8, u8) = (220, 232, 248);
const BG_BOT: (u8, u8, u8) = (203, 221, 245);
const AMBER: (u8, u8, u8) = (0, 103, 192); // Aero Light: cobalt accent
const INDIGO: (u8, u8, u8) = (0, 103, 192); // Aero Light: cobalt
const TEXT: (u8, u8, u8) = (17, 24, 39);
const DIM: (u8, u8, u8) = (71, 85, 105);
const WIN_BG: (u8, u8, u8) = (255, 255, 255);
const WIN_TITLE: (u8, u8, u8) = (240, 245, 252);

struct Win {
    x: u32,
    y: u32,
    w: u32,
    h: u32,
    title: &'static str,
    body: &'static str,
}

static mut WINS: [Win; 7] = [
    Win { x: 150, y: 150, w: 470, h: 250, title: "zik-sh — terminal", body: "" },
    Win { x: 620, y: 210, w: 400, h: 200, title: "zos", body: "hello    1.0  installed\nsysinfo  1.0  installed\nmotd     1.0  -\nzikcalc  1.0  -" },
    Win { x: 400, y: 470, w: 380, h: 170, title: "system", body: "kernel  7.3.11-ZIKOS\nshell   zik-sh\nserver  ZikD\nwm      ZikWM (Noor)" },
    Win { x: 880, y: 470, w: 320, h: 190, title: "files — /etc", body: "" },
    Win { x: 200, y: 430, w: 300, h: 150, title: "settings", body: "" },
    Win { x: 980, y: 120, w: 280, h: 220, title: "notes", body: "" },
    Win { x: 640, y: 560, w: 260, h: 150, title: "calc", body: "" },
];
static mut SET_BODY: [u8; 256] = [0; 256];
static mut SET_LEN: usize = 0;
static mut SET_SEL: usize = 0;
static mut NOTE: [u8; 600] = [0; 600];
static mut NOTE_LEN: usize = 0;
static mut NOTE_SAVED: bool = true;
static mut CALC_IN: [u8; 48] = [0; 48];
static mut CALC_LEN: usize = 0;
static mut CALC_RES: [u8; 40] = [0; 40];
static mut CALC_RLEN: usize = 0;
static mut WP: usize = 0;
const WP_NAMES: [&str; 3] = ["Noor", "Qamar", "Sahar"];
const WP_TOP: [(u8, u8, u8); 3] = [(220, 232, 248), (228, 240, 252), (214, 228, 246)];
const WP_BOT: [(u8, u8, u8); 3] = [(203, 221, 245), (203, 223, 245), (196, 214, 240)];
const TZ_LIST: [&str; 5] = ["+05:30", "+00:00", "+03:00", "+09:00", "-05:00"];
static mut FOCUS: usize = 0;
static mut KFD: isize = -1;
static mut MFD: isize = -1;
static mut TFD: isize = -1;
static mut T_MINX: i32 = 0;
static mut T_MAXX: i32 = 1;
static mut T_MINY: i32 = 0;
static mut T_MAXY: i32 = 1;
static mut CUR_X: u32 = 640;
static mut CUR_Y: u32 = 400;
static mut ORDER: [usize; 7] = [1, 2, 3, 4, 5, 6, 0];
static mut MAXED: [bool; 7] = [false; 7];
static mut SAVE_RECT: [(u32, u32, u32, u32); 7] = [(0, 0, 0, 0); 7];
static mut RESIZE: i32 = -1;
static mut RESIZE_DX: i32 = 0;
static mut RESIZE_DY: i32 = 0;
static mut BACK: *mut u8 = core::ptr::null_mut();
static mut DRAG: i32 = -1;
static mut DRAG_DX: i32 = 0;
static mut DRAG_DY: i32 = 0;
static mut TERM_IN: [u8; 78] = [0; 78];
static mut TERM_INLEN: usize = 0;
static mut TERM_LINES: [[u8; 58]; 8] = [[0; 58]; 8];
static mut TERM_LEN: [usize; 8] = [0; 8];
static mut TERM_N: usize = 0;
static mut VIEW: bool = false;
static mut VIEW_LINES: [[u8; 58]; 14] = [[0; 58]; 14];
static mut VIEW_LEN: [usize; 14] = [0; 14];
static mut VIEW_N: usize = 0;
static mut VIEW_NAME: [u8; 64] = [0; 64];
static mut VIEW_NAME_LEN: usize = 0;
static mut CTX: bool = false;
static mut CTX_X: u32 = 0;
static mut CTX_Y: u32 = 0;
static mut CTX_SEL: usize = 0;
const CTX_ITEMS: [&str; 3] = ["Terminal", "Files", "Close menu"];
static mut CLOSED: [bool; 7] = [false, true, true, true, true, true, true];
static mut MINI: [bool; 7] = [false; 7];
static mut HSAVE: [u32; 7] = [0; 7];
static mut FILE_SEL: usize = 0;
static mut FILE_PATH: [u8; 64] = [0; 64];
static mut FILE_PATH_LEN: usize = 0;
static mut TITLE_BUF: [u8; 80] = [0; 80];
static mut KEYS: bool = false;
static mut POWER: bool = false;
static mut ABOUT: bool = false;
static mut QS: bool = false;
static mut NOTIF: bool = false;
static mut CAL: bool = false;
static mut INST: bool = false;
static mut INST_OUT: [[u8; 100]; 12] = [[0; 100]; 12];
static mut INST_N: usize = 0;
static mut INST_LEN: [usize; 12] = [0; 12];
static mut LAST_CLICK_MS: u64 = 0;
static mut LAST_CLICK_WIN: usize = 99;
static mut QS_TZ: [u8; 16] = [0; 16];
static mut QS_TZ_LEN: usize = 0;
static mut OV: bool = false;
static mut STORE: bool = false;
static mut ZK: bool = false;
static mut ZK_IN: [u8; 96] = [0; 96];
static mut ZK_INLEN: usize = 0;
static mut ZK_OUT: [[u8; 100]; 10] = [[0; 100]; 10];
static mut ZK_N: usize = 0;
static mut ZK_LEN: [usize; 10] = [0; 10];

// ---------- v32.0.0: theme (aero-light default / noor-dark via /etc/zikrc) ----------
static mut THEME_DARK: bool = false;

fn c_amber() -> (u8, u8, u8) { if unsafe { THEME_DARK } { (139, 108, 255) } else { (0, 103, 192) } }
fn c_indigo() -> (u8, u8, u8) { if unsafe { THEME_DARK } { (72, 148, 255) } else { (0, 103, 192) } }
fn c_text() -> (u8, u8, u8) { if unsafe { THEME_DARK } { (232, 232, 244) } else { (17, 24, 39) } }
fn c_dim() -> (u8, u8, u8) { if unsafe { THEME_DARK } { (130, 132, 160) } else { (71, 85, 105) } }
fn c_winbg() -> (u8, u8, u8) { if unsafe { THEME_DARK } { (20, 18, 44) } else { (255, 255, 255) } }
fn wp_top(i: usize) -> (u8, u8, u8) {
    if unsafe { THEME_DARK } { [(22, 16, 56), (6, 26, 46), (44, 18, 48)][i % 3] } else { [(220, 232, 248), (228, 240, 252), (214, 228, 246)][i % 3] }
}
fn wp_bot(i: usize) -> (u8, u8, u8) {
    if unsafe { THEME_DARK } { [(8, 6, 22), (3, 10, 18), (12, 8, 16)][i % 3] } else { [(203, 221, 245), (203, 223, 245), (196, 214, 240)][i % 3] }
}

static mut DRAW_PENDING: bool = false;
static mut FRAC_X: i32 = 0;
static mut FRAC_Y: i32 = 0;
static mut ALT_DOWN: bool = false;
static mut STATS_MS: u64 = 0;
static mut STATS: (u32, u32, u32) = (0, 0, 0);
static mut STORE_SEL: usize = 0;
static mut OV_SEL: usize = 0;
static mut QS_SEL: usize = 0;
static mut POWER_SEL: usize = 0;
static mut LAUNCHER: bool = false;
static mut LQ: [u8; 24] = [0; 24];
static mut LQLEN: usize = 0;
static mut LAUNCH_SEL: usize = 0;
static mut FILE_LINES: [[u8; 58]; 8] = [[0; 58]; 8];
static mut FILE_LEN: [usize; 8] = [0; 8];
static mut FILE_N: usize = 0;
const LAUNCH_ITEMS: [&str; 8] = ["Terminal", "zos", "Files", "System", "Settings", "Editor", "Calc", "Quit"];

/// Read a directory and keep the first 8 names for the files window.
unsafe fn files_load(dir: &str) {
    let n = if dir.len() > 63 { 63 } else { dir.len() };
    FILE_PATH[..n].copy_from_slice(&dir.as_bytes()[..n]);
    FILE_PATH_LEN = n;
    FILE_SEL = 0;
    let mut pb = PathBuf::from(dir);
    let fd = openat(pb.as_ptr(), O_RDONLY | O_DIRECTORY, 0);
    if fd < 0 {
        return;
    }
    let mut buf = [0u8; 4096];
    FILE_N = 0;
    loop {
        let n = getdents64(fd, buf.as_mut_ptr(), buf.len());
        if n <= 0 {
            break;
        }
        let mut off = 0usize;
        while off < n as usize && FILE_N < 8 {
            let reclen = u16::from_le_bytes([buf[off + 16], buf[off + 17]]) as usize;
            let name_ptr = &buf[off + 19..off + reclen];
            let mut nl = 0;
            while nl < name_ptr.len() && name_ptr[nl] != 0 {
                nl += 1;
            }
            if let Ok(name) = core::str::from_utf8(&name_ptr[..nl]) {
                if name != "." && name != ".." {
                    let m = if name.len() > 57 { 57 } else { name.len() };
                    FILE_LINES[FILE_N][..m].copy_from_slice(&name.as_bytes()[..m]);
                    FILE_LEN[FILE_N] = m;
                    FILE_N += 1;
                }
            }
            off += reclen;
        }
    }
    close(fd);
    // ".." entry to go up one directory (not at "/")
    if !(FILE_PATH_LEN == 1 && FILE_PATH[0] == b'/') {
        let mut i = FILE_N;
        while i > 0 && i < 8 {
            FILE_LINES[i] = FILE_LINES[i - 1];
            FILE_LEN[i] = FILE_LEN[i - 1];
            i -= 1;
        }
        FILE_LINES[0][0] = b'.';
        FILE_LINES[0][1] = b'.';
        FILE_LEN[0] = 2;
        if FILE_N < 8 {
            FILE_N += 1;
        }
    }
}

/// Show a file in the viewer overlay (first 14 lines).
unsafe fn view_file(path: &str, name: &str) {
    let mut fb = [0u8; 4096];
    let n = crate::shell::read_file(path, &mut fb);
    if n <= 0 {
        return;
    }
    let text = core::str::from_utf8(&fb[..n as usize]).unwrap_or("");
    VIEW_N = 0;
    for line in text.lines() {
        if VIEW_N >= 14 {
            break;
        }
        let t = line.trim_end_matches('\r');
        let m = if t.len() > 57 { 57 } else { t.len() };
        VIEW_LINES[VIEW_N][..m].copy_from_slice(&t.as_bytes()[..m]);
        VIEW_LEN[VIEW_N] = m;
        VIEW_N += 1;
    }
    let nm = if name.len() > 63 { 63 } else { name.len() };
    VIEW_NAME[..nm].copy_from_slice(&name.as_bytes()[..nm]);
    VIEW_NAME_LEN = nm;
    VIEW = true;
}

/// The file viewer overlay.
unsafe fn draw_view() {
    let px = (FB_W / 2).saturating_sub(260);
    let py = 120u32;
    let pw = 520u32;
    let ph = 14 * 14 + 60;
    fb_rect(px + 5, py + 6, pw, ph, 4, 4, 10);
    fb_rect(px, py, pw, ph, 18, 18, 34);
    fb_rect(px, py, pw, 2, c_amber().0, c_amber().1, c_amber().2);
    let t = core::str::from_utf8(&VIEW_NAME[..VIEW_NAME_LEN]).unwrap_or("file");
    fb_text(px + 12, py + 10, t, 1, c_amber().0, c_amber().1, c_amber().2);
    fb_text(px + pw - 110, py + 10, "Esc: close", 1, c_dim().0, c_dim().1, c_dim().2);
    let mut ly = py + 32;
    let mut i = 0usize;
    while i < VIEW_N {
        if let Ok(line) = core::str::from_utf8(&VIEW_LINES[i][..VIEW_LEN[i]]) {
            fb_text(px + 12, ly, line, 1, c_text().0, c_text().1, c_text().2);
        }
        ly += 14;
        i += 1;
    }
}

/// Quick settings (Cosmic): top-right button -> wallpaper, about, settings, power.
/// Workspace overview (Cosmic): F3 -> open windows list, Enter focuses.
const STORE_ITEMS: [&str; 4] = ["hello", "motd", "sysinfo", "zikcalc"];

/// Zikriyon Store (Cosmic): F6 -> zos repo packages, Enter installs.
unsafe fn draw_store() {
    let pw = 420u32;
    let ph = 4 * 36 + 70;
    let px = (FB_W - pw) / 2;
    let py = 140u32;
    fb_rect(px + 6, py + 8, pw, ph, 4, 4, 12);
    fb_rect(px, py, pw, ph, 24, 18, 60);
    fb_rect(px, py, pw, 2, c_amber().0, c_amber().1, c_amber().2);
    fb_text(px + 16, py + 12, "Zikriyon Store", 2, c_text().0, c_text().1, c_text().2);
    fb_text(px + 16, py + 40, "zos packages (offline repo /zos/repo)", 1, c_dim().0, c_dim().1, c_dim().2);
    let mut i = 0usize;
    while i < 4 {
        let iy = py + 66 + i as u32 * 36;
        let sel = i == STORE_SEL;
        let mut ip = PathBuf::from("/var/lib/zos/installed/");
        ip.push(STORE_ITEMS[i]);
        let mut fb2 = [0u8; 64];
        let inst = crate::shell::read_file(ip.as_str(), &mut fb2) >= 0;
        fb_rect(px + 10, iy, pw - 20, 32, if sel { 56 } else { 26 }, if sel { 44 } else { 20 }, if sel { 112 } else { 62 });
        fb_text(px + 20, iy + 11, STORE_ITEMS[i], 1, c_text().0, c_text().1, c_text().2);
        fb_text(px + pw - 110, iy + 11, if inst { "installed" } else { "install (Enter)" }, 1, if inst { c_amber().0 } else { c_dim().0 }, if inst { c_amber().1 } else { c_dim().1 }, if inst { c_amber().2 } else { c_dim().2 });
        i += 1;
    }
    fb_text(px + 16, py + ph - 18, "Up/Down + Enter = install  |  Esc = band", 1, c_dim().0, c_dim().1, c_dim().2);
}

unsafe fn store_choose() {
    let name = STORE_ITEMS[STORE_SEL];
    let mut cmd = [0u8; 48];
    let pre = b"zos install ";
    cmd[..12].copy_from_slice(pre);
    let nb = name.as_bytes();
    cmd[12..12 + nb.len()].copy_from_slice(nb);
    crate::shell::run(core::str::from_utf8(&cmd[..12 + nb.len()]).unwrap_or("zos list"));
    draw_all();
}

unsafe fn draw_ov() {
    let pw = 420u32;
    let ph = 7 * 34 + 64;
    let px = (FB_W - pw) / 2;
    let py = 120u32;
    fb_rect(px + 6, py + 8, pw, ph, 4, 4, 12);
    fb_rect(px, py, pw, ph, 24, 18, 60);
    fb_rect(px, py, pw, 2, c_indigo().0, c_indigo().1, c_indigo().2);
    fb_text(px + 16, py + 12, "Workspace overview", 1, c_amber().0, c_amber().1, c_amber().2);
    let mut i = 0usize;
    while i < 7 {
        let iy = py + 40 + i as u32 * 34;
        let open = !CLOSED[i];
        let sel = i == OV_SEL;
        fb_rect(px + 10, iy, pw - 20, 30, if sel { 56 } else { 26 }, if sel { 44 } else { 20 }, if sel { 112 } else { 62 });
        fb_text(px + 20, iy + 10, WINS[i].title, 1, if open { c_text().0 } else { c_dim().0 }, if open { c_text().1 } else { c_dim().1 }, if open { c_text().2 } else { c_dim().2 });
        if i == FOCUS {
            fb_text(px + pw - 90, iy + 10, "focused", 1, c_amber().0, c_amber().1, c_amber().2);
        } else if !open {
            fb_text(px + pw - 70, iy + 10, "closed", 1, c_dim().0, c_dim().1, c_dim().2);
        }
        i += 1;
    }
    fb_text(px + 16, py + ph - 18, "Up/Down + Enter = focus  |  Esc = band", 1, c_dim().0, c_dim().1, c_dim().2);
}

unsafe fn ov_choose() {
    if CLOSED[OV_SEL] {
        CLOSED[OV_SEL] = false;
        MINI[OV_SEL] = false;
    }
    FOCUS = OV_SEL;
    raise_window(FOCUS);
    OV = false;
    draw_all();
}

/// Bottom dock (Cosmic): emblem (launcher), pinned apps, clock.
unsafe fn draw_dock() {
    let dh = 46u32;
    let dy = FB_H - dh;
    fb_rect(0, dy, FB_W, dh, 236, 242, 251);
    fb_rect(0, dy, FB_W, 1, 255, 255, 255);
    fb_rect(0, dy + 1, FB_W, 1, 203, 213, 225);
    // Windows 11 style: start button + pinned apps centered
    let gx = (FB_W - 224) / 2;
    fb_rect(gx, dy + 5, 36, 34, 30, 24, 70);
    fb_text(gx + 12, dy + 14, "Z", 2, c_amber().0, c_amber().1, c_amber().2);
    // pinned apps: terminal, files, settings, store
    let pinned: [usize; 4] = [0, 3, 4, 99];
    let labels = ["T", "F", "S", "!"];
    let mut i = 0usize;
    while i < 4 {
        let bx = gx + 44 + i as u32 * 46;
        let active = i < 3 && FOCUS == pinned[i];
        fb_rect(bx, dy + 6, 36, 34, if active { 214 } else { 255 }, if active { 230 } else { 255 }, if active { 248 } else { 255 });
        if active {
            fb_rect(bx, dy + 40, 36, 2, c_amber().0, c_amber().1, c_amber().2);
        }
        fb_text(bx + 14, dy + 14, labels[i], 1, if active { 255 } else { c_text().0 }, if active { 255 } else { c_text().1 }, if active { 255 } else { c_text().2 });
        i += 1;
    }
    // active window pills (open windows) after the pinned apps
    {
        let mut px = gx + 44 + 4 * 46 + 12;
        let mut i = 0usize;
        while i < 7 && px + 72 < FB_W.saturating_sub(228) {
            if !CLOSED[i] {
                let t = WINS[i].title;
                // byte-safe truncation (titles have multi-byte chars like the em dash)
                let mut sb = [0u8; 8];
                let mut sl = 0usize;
                for &c in t.as_bytes() {
                    if sl >= 8 || c >= 0x80 {
                        break;
                    }
                    sb[sl] = c;
                    sl += 1;
                }
                let short = core::str::from_utf8(&sb[..sl]).unwrap_or("");
                let active = i == FOCUS;
                fb_rect(px, dy + 8, 68, 28, if active { 214 } else { 255 }, if active { 230 } else { 255 }, if active { 248 } else { 255 });
                fb_text(px + 6, dy + 17, short, 1, c_text().0, c_text().1, c_text().2);
                if active {
                    let indicator = if THEME_DARK { c_amber() } else { (0, 103, 192) };
                    fb_rect(px, dy + 38, 68, 2, indicator.0, indicator.1, indicator.2);
                }
                px += 76;
            }
            i += 1;
        }
    }
    // hover tooltip over a pinned app tile (Windows 11 style preview name)
    if CUR_Y >= dy && CUR_Y < FB_H {
        let gx = (FB_W - 224) / 2;
        if CUR_X >= gx + 44 && CUR_X < gx + 44 + 4 * 46 {
            let slot = ((CUR_X - gx - 44) / 46) as usize;
            if slot < 3 {
                let t = WINS[pinned[slot]].title;
                let tw = t.len() as u32 * 8 + 16;
                let tx = if CUR_X > tw / 2 { CUR_X - tw / 2 } else { 4 };
                let ty = dy - 26;
                fb_rect(tx, ty, tw, 20, 30, 24, 72);
                fb_rect(tx, ty, tw, 1, c_amber().0, c_amber().1, c_amber().2);
                fb_text(tx + 8, ty + 6, t, 1, c_text().0, c_text().1, c_text().2);
            }
        }
    }
    // system tray: net / volume / battery
    let mut rb = [0u8; 256];
    let mut net_on = false;
    let n = crate::shell::read_file("/proc/net/route", &mut rb);
    if n > 0 {
        let t = core::str::from_utf8(&rb[..n as usize]).unwrap_or("");
        let mut lines = t.split('\n');
        lines.next();
        for line in lines {
            let mut it = line.split_whitespace();
            let _iface = it.next();
            if it.next() == Some("00000000") {
                net_on = true;
            }
        }
    }
    let mut bb = [0u8; 32];
    let mut bat_ok = false;
    let bn = crate::shell::read_file("/sys/class/power_supply/BAT0/capacity", &mut bb);
    let mut bat = 0u32;
    if bn > 0 {
        for c in bb[..bn as usize].iter() {
            if *c >= b'0' && *c <= b'9' {
                bat = bat * 10 + (*c - b'0') as u32;
                bat_ok = true;
            } else if bat_ok {
                break;
            }
        }
    }
    let tx = FB_W.saturating_sub(220);
    let tray_text = if THEME_DARK { c_dim() } else { (17, 24, 39) };
    let net_dot = if net_on { (34, 197, 94) } else { (148, 163, 184) };
    fb_rect(tx.saturating_sub(8), dy + 18, 4, 4, net_dot.0, net_dot.1, net_dot.2);
    fb_text(tx, dy + 16, "NET", 1, tray_text.0, tray_text.1, tray_text.2);
    fb_text(tx + 40, dy + 16, "VOL", 1, tray_text.0, tray_text.1, tray_text.2);
    let mut bat_s = [0u8; 8];
    bat_s[0] = b'B';
    bat_s[1] = b'A';
    bat_s[2] = b'T';
    bat_s[3] = b' ';
    if bat_ok {
        bat_s[4] = b'0' + (bat / 10) as u8;
        bat_s[5] = b'0' + (bat % 10) as u8;
        bat_s[6] = b'%';
        fb_text(tx + 88, dy + 16, core::str::from_utf8(&bat_s[..7]).unwrap_or("BAT"), 1, tray_text.0, tray_text.1, tray_text.2);
    } else {
        fb_text(tx + 88, dy + 16, "BAT AC", 1, tray_text.0, tray_text.1, tray_text.2);
    }
    // clock on the right
    let t = realtime_secs();
    let secs = t.rem_euclid(86400);
    let hh = ((secs / 3600) as u32 + 5) % 24;
    let mm = ((secs % 3600) / 60) as u32;
    let mut cb = [0u8; 8];
    cb[0] = b'0' + (hh / 10) as u8;
    cb[1] = b'0' + (hh % 10) as u8;
    cb[2] = b':';
    cb[3] = b'0' + (mm / 10) as u8;
    cb[4] = b'0' + (mm % 10) as u8;
    fb_text(FB_W - 70, dy + 16, core::str::from_utf8(&cb[..5]).unwrap_or("--:--"), 1, c_text().0, c_text().1, c_text().2);
}


/// Zinkyte browser (GUI panel, F7): address/search input + result text.
unsafe fn zk_run() {
    let mut cmd = [0u8; 140];
    let pre = b"zinkyte ";
    cmd[..8].copy_from_slice(pre);
    let q = &ZK_IN[..ZK_INLEN];
    cmd[8..8 + q.len()].copy_from_slice(q);
    let c = core::str::from_utf8(&cmd[..8 + q.len()]).unwrap_or("zinkyte");
    crate::shell::run_capture(c, "/tmp/zinkte.out");
    ZK_N = 0;
    let mut b = [0u8; 2048];
    let n = crate::shell::read_file("/tmp/zinkte.out", &mut b);
    if n > 0 {
        let t = core::str::from_utf8(&b[..n as usize]).unwrap_or("");
        for line in t.split('\n') {
            if ZK_N >= 10 {
                break;
            }
            let lb = line.as_bytes();
            let ln = if lb.len() > 99 { 99 } else { lb.len() };
            ZK_OUT[ZK_N][..ln].copy_from_slice(&lb[..ln]);
            ZK_LEN[ZK_N] = ln;
            ZK_N += 1;
        }
    }
}

unsafe fn draw_zk() {
    let pw = 760u32;
    let ph = 460u32;
    let px = (FB_W - pw) / 2;
    let py = 90u32;
    fb_rect(px + 6, py + 8, pw, ph, 4, 4, 12);
    fb_rect(px, py, pw, ph, 22, 18, 52);
    fb_rect(px, py, pw, 2, c_amber().0, c_amber().1, c_amber().2);
    fb_text(px + 16, py + 12, "Zinkyte", 2, c_text().0, c_text().1, c_text().2);
    let mut eb = [0u8; 32];
    let n = crate::shell::read_file("/etc/zinkte.conf", &mut eb);
    let eng = if n > 0 { core::str::from_utf8(&eb[..n as usize]).unwrap_or("engine zinkyte") } else { "engine zinkyte" };
    fb_text(px + 130, py + 18, eng.trim(), 1, c_dim().0, c_dim().1, c_dim().2);
    // input field
    fb_rect(px + 14, py + 48, pw - 28, 28, 14, 12, 34);
    if ZK_INLEN == 0 {
        fb_text(px + 22, py + 58, "type a search or https://address, Enter = go", 1, c_dim().0, c_dim().1, c_dim().2);
    } else {
        fb_text(px + 22, py + 58, core::str::from_utf8(&ZK_IN[..ZK_INLEN]).unwrap_or(""), 1, c_text().0, c_text().1, c_text().2);
    }
    // output
    let mut i = 0usize;
    while i < ZK_N {
        let ly = py + 92 + i as u32 * 26;
        fb_text(px + 16, ly, core::str::from_utf8(&ZK_OUT[i][..ZK_LEN[i]]).unwrap_or(""), 1, c_text().0, c_text().1, c_text().2);
        i += 1;
    }
    if ZK_N == 0 {
        fb_text(px + 16, py + 96, "Search: Zinkyte (default), Google, Bing, DuckDuckGo, Brevo", 1, c_dim().0, c_dim().1, c_dim().2);
        fb_text(px + 16, py + 122, "switch engine:  zinkyte engine google   (terminal)", 1, c_dim().0, c_dim().1, c_dim().2);
    }
    fb_text(px + 16, py + ph - 20, "Enter = search/open  |  Esc = band  |  Backspace = delete", 1, c_dim().0, c_dim().1, c_dim().2);
}


/// Calendar flyout (Win11): dock clock pe click -> current month grid, today highlighted.
unsafe fn draw_cal() {
    let pw = 300u32;
    let ph = 240u32;
    let px = FB_W.saturating_sub(pw + 16);
    let py = FB_H.saturating_sub(44 + ph + 10);
    fb_rect(px + 5, py + 6, pw, ph, 4, 4, 12);
    fb_rect(px, py, pw, ph, 24, 18, 60);
    fb_rect(px, py, pw, 2, c_amber().0, c_amber().1, c_amber().2);
    let t = realtime_secs();
    let days = t.div_euclid(86400) + 5 * 3600 / 86400; // rough IST day shift
    let (yy, mo, dd) = crate::shell::civil_from_days(days);
    let months = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
    let mn = months[if mo >= 1 && mo <= 12 { (mo - 1) as usize } else { 0 }];
    fb_text(px + 14, py + 12, mn, 1, c_amber().0, c_amber().1, c_amber().2);
    fb_text(px + 14 + mn.len() as u32 * 8 + 8, py + 12, core::str::from_utf8(&yy_digits(yy)).unwrap_or("2026"), 1, c_dim().0, c_dim().1, c_dim().2);
    let hdr = ["Mo", "Tu", "We", "Th", "Fr", "Sa", "Su"];
    let mut i = 0usize;
    while i < 7 {
        fb_text(px + 16 + i as u32 * 38, py + 40, hdr[i], 1, c_dim().0, c_dim().1, c_dim().2);
        i += 1;
    }
    // weekday of the 1st: 1970-01-01 was a Thursday (4 with Monday = 0)
    let first = days - (dd as i64 - 1);
    let wd = ((first + 3).rem_euclid(7)) as u32;
    // days in month
    let mut dim = 31u32;
    if mo == 4 || mo == 6 || mo == 9 || mo == 11 { dim = 30; }
    if mo == 2 { dim = if (yy % 4 == 0 && yy % 100 != 0) || yy % 400 == 0 { 29 } else { 28 }; }
    let mut d = 1u32;
    while d <= dim {
        let cell = wd + d - 1;
        let col = cell % 7;
        let row = cell / 7;
        let cx = px + 16 + col * 38;
        let cy = py + 60 + row * 26;
        if d == dd {
            fb_rect(cx - 4, cy - 4, 30, 22, 92, 70, 180);
        }
        let mut db = [0u8; 4];
        db[0] = b'0' + (d / 10) as u8;
        db[1] = b'0' + (d % 10) as u8;
        fb_text(cx, cy, core::str::from_utf8(&db[..2]).unwrap_or("1"), 1, c_text().0, c_text().1, c_text().2);
        d += 1;
    }
    fb_text(px + 14, py + ph - 18, "Esc / click = band", 1, c_dim().0, c_dim().1, c_dim().2);
}

fn yy_digits(yy: i64) -> [u8; 4] {
    let y = if yy < 0 { 0 } else { yy as u32 };
    [b'0' + (y / 1000) as u8, b'0' + ((y / 100) % 10) as u8, b'0' + ((y / 10) % 10) as u8, b'0' + (y % 10) as u8]
}


/// Installer wizard (GUI, F8): install ZikriyonOS to /dev/vda with a partition table.
unsafe fn inst_run() {
    crate::shell::run_capture("install /dev/vda part", "/tmp/inst.out");
    INST_N = 0;
    let mut b = [0u8; 2048];
    let n = crate::shell::read_file("/tmp/inst.out", &mut b);
    if n > 0 {
        let t = core::str::from_utf8(&b[..n as usize]).unwrap_or("");
        for line in t.split('\n') {
            if INST_N >= 12 {
                break;
            }
            let lb = line.as_bytes();
            let ln = if lb.len() > 99 { 99 } else { lb.len() };
            INST_OUT[INST_N][..ln].copy_from_slice(&lb[..ln]);
            INST_LEN[INST_N] = ln;
            INST_N += 1;
        }
    }
}

unsafe fn draw_inst() {
    let pw = 720u32;
    let ph = 380u32;
    let px = (FB_W - pw) / 2;
    let py = 120u32;
    fb_rect(px + 6, py + 8, pw, ph, 4, 4, 12);
    fb_rect(px, py, pw, ph, 24, 18, 60);
    fb_rect(px, py, pw, 2, c_amber().0, c_amber().1, c_amber().2);
    fb_text(px + 16, py + 14, "Install ZikriyonOS", 2, c_text().0, c_text().1, c_text().2);
    fb_text(px + 16, py + 52, "Disk: /dev/vda  ->  MBR partition table + ESP (0xEF) at LBA 2048", 1, c_dim().0, c_dim().1, c_dim().2);
    fb_text(px + 16, py + 72, "Writes: bzImage, initramfs, BOOTX64.EFI, grub.cfg, BIOS boot code + core.img", 1, c_dim().0, c_dim().1, c_dim().2);
    fb_text(px + 16, py + 96, "Enter = install   |   Esc = band", 1, c_amber().0, c_amber().1, c_amber().2);
    let mut i = 0usize;
    while i < INST_N {
        let ly = py + 124 + i as u32 * 20;
        fb_text(px + 16, ly, core::str::from_utf8(&INST_OUT[i][..INST_LEN[i]]).unwrap_or(""), 1, c_text().0, c_text().1, c_text().2);
        i += 1;
    }
    if INST_N == 0 {
        fb_text(px + 16, py + 130, "Enter dabao — install shuru hoga (disk ka data mit jayega)", 1, c_dim().0, c_dim().1, c_dim().2);
    }
    fb_text(px + 16, py + ph - 22, "install ke baad reboot karo: BIOS aur UEFI dono se disk boot hogi", 1, c_dim().0, c_dim().1, c_dim().2);
}

unsafe fn draw_bell_btn() {
    let bx = FB_W.saturating_sub(110);
    fb_rect(bx, 10, 44, 28, 30, 24, 70);
    fb_rect(bx, 10, 44, 1, c_amber().0, c_amber().1, c_amber().2);
    fb_text(bx + 18, 20, "!", 1, c_text().0, c_text().1, c_text().2);
}

/// Notification center (Cosmic): bell button -> system notifications.
unsafe fn draw_notif() {
    let pw = 340u32;
    let ph = 4 * 40 + 52;
    let px = FB_W.saturating_sub(pw + 16);
    let py = 46u32;
    fb_rect(px + 5, py + 6, pw, ph, 4, 4, 12);
    fb_rect(px, py, pw, ph, 24, 18, 60);
    fb_rect(px, py, pw, 2, c_amber().0, c_amber().1, c_amber().2);
    fb_text(px + 14, py + 12, "Notifications", 1, c_amber().0, c_amber().1, c_amber().2);
    let (mem_pct, _load, up_min) = sys_stats();
    let mut n1 = [0u8; 32];
    let a = b"ZikriyonOS 32.0.0 - boot complete";
    n1[..a.len()].copy_from_slice(a);
    let mut n2 = [0u8; 32];
    n2[..16].copy_from_slice(b"RAM used: ");
    n2[16] = b'0' + (mem_pct / 10) as u8;
    n2[17] = b'0' + (mem_pct % 10) as u8;
    n2[18] = b'%';
    let mut n3 = [0u8; 32];
    n3[..12].copy_from_slice(b"Uptime: ");
    n3[12] = b'0' + (up_min / 60 / 10) as u8;
    n3[13] = b'0' + ((up_min / 60) % 10) as u8;
    n3[14] = b'h';
    n3[15] = b' ';
    n3[16] = b'0' + ((up_min % 60) / 10) as u8;
    n3[17] = b'0' + ((up_min % 60) % 10) as u8;
    n3[18] = b'm';
    let items: [&str; 4] = [
        core::str::from_utf8(&n1).unwrap_or("ZikriyonOS"),
        core::str::from_utf8(&n2[..19]).unwrap_or("RAM"),
        core::str::from_utf8(&n3[..19]).unwrap_or("Uptime"),
        "No other notifications",
    ];
    let mut i = 0usize;
    while i < 4 {
        let iy = py + 40 + i as u32 * 40;
        fb_rect(px + 10, iy, pw - 20, 34, 30, 24, 74);
        fb_rect(px + 10, iy, 3, 34, c_amber().0, c_amber().1, c_amber().2);
        fb_text(px + 22, iy + 12, items[i], 1, c_text().0, c_text().1, c_text().2);
        i += 1;
    }
    fb_text(px + 14, py + ph - 16, "Esc / click = band", 1, c_dim().0, c_dim().1, c_dim().2);
}

unsafe fn draw_qs_btn() {
    let bx = FB_W.saturating_sub(56);
    fb_rect(bx, 10, 44, 28, 30, 24, 70);
    fb_rect(bx, 10, 44, 1, c_indigo().0, c_indigo().1, c_indigo().2);
    fb_text(bx + 14, 20, "QS", 1, c_text().0, c_text().1, c_text().2);
}

unsafe fn qs_labels() -> ([&'static str; 5], [&'static str; 5]) {
    let names = ["Wallpaper", "Timezone", "About ZikriyonOS", "Settings", "Power"];
    let mut vals = ["", "", "", "", ""];
    vals[0] = WP_NAMES[WP % 3];
    let mut tz = [0u8; 32];
    let t = crate::shell::read_file("/etc/timezone", &mut tz);
    let src: &[u8] = if t > 0 { &tz[..t as usize] } else { b"+05:30\n" };
    let mut n = 0usize;
    while n < src.len() && n < 15 && src[n] != b'\n' && src[n] != b'\r' && src[n] != b' ' {
        QS_TZ[n] = src[n];
        n += 1;
    }
    QS_TZ_LEN = n;
    vals[1] = core::str::from_utf8(&QS_TZ[..QS_TZ_LEN]).unwrap_or("+05:30");
    (names, vals)
}

/// Cycle /etc/timezone through TZ_LIST (quick settings row).
unsafe fn tz_cycle() {
    let mut tz = [0u8; 32];
    let t = crate::shell::read_file("/etc/timezone", &mut tz);
    let cur = if t > 0 { core::str::from_utf8(&tz[..t as usize]).unwrap_or("+05:30").trim() } else { "+05:30" };
    let mut idx = 0usize;
    let mut i = 0usize;
    while i < 5 {
        if TZ_LIST[i] == cur {
            idx = i;
        }
        i += 1;
    }
    let next = TZ_LIST[(idx + 1) % 5];
    let p = PathBuf::from("/etc/timezone");
    let fd = unsafe { openat(p.as_ptr(), O_WRONLY | O_CREAT | O_TRUNC, 0o644) };
    if fd >= 0 {
        let mut buf = [0u8; 16];
        let mut k = 0usize;
        for &c in next.as_bytes() {
            buf[k] = c;
            k += 1;
        }
        buf[k] = b'\n';
        unsafe { write(fd, buf.as_ptr(), k + 1) };
        unsafe { close(fd) };
    }
}

unsafe fn draw_qs() {
    let pw = 320u32;
    let ph = 5 * 34 + 56;
    let px = FB_W.saturating_sub(pw + 16);
    let py = 46u32;
    fb_rect(px + 5, py + 6, pw, ph, 4, 4, 12);
    fb_rect(px, py, pw, ph, 24, 18, 60);
    fb_rect(px, py, pw, 2, c_indigo().0, c_indigo().1, c_indigo().2);
    fb_text(px + 14, py + 12, "Quick settings", 1, c_amber().0, c_amber().1, c_amber().2);
    let (names, vals) = qs_labels();
    let mut i = 0usize;
    while i < 5 {
        let iy = py + 36 + i as u32 * 34;
        let sel = i == QS_SEL;
        fb_rect(px + 10, iy, pw - 20, 30, if sel { 56 } else { 30 }, if sel { 44 } else { 24 }, if sel { 112 } else { 74 });
        fb_text(px + 20, iy + 10, names[i], 1, c_text().0, c_text().1, c_text().2);
        if i == 0 || i == 1 {
            fb_text(px + 150, iy + 10, vals[i], 1, c_amber().0, c_amber().1, c_amber().2);
        }
        i += 1;
    }
    fb_text(px + 14, py + ph - 16, "Up/Down + Enter  |  Esc = band", 1, c_dim().0, c_dim().1, c_dim().2);
}

unsafe fn qs_choose() {
    match QS_SEL {
        0 => { WP = (WP + 1) % 3; }
        1 => { tz_cycle(); }
        2 => { QS = false; ABOUT = true; }
        3 => { QS = false; LAUNCHER = true; LAUNCH_SEL = 4; LQLEN = 0; }
        4 => { QS = false; POWER = true; POWER_SEL = 0; }
        _ => {}
    }
    draw_all();
}


/// Live system stats: (RAM used %, 1-min load x10, uptime minutes).
unsafe fn sys_stats() -> (u32, u32, u32) {
    let now = mono_ms();
    if STATS_MS != 0 && now.saturating_sub(STATS_MS) < 1000 {
        return STATS;
    }
    STATS_MS = if now == 0 { 1 } else { now };
    let mut mb = [0u8; 512];
    let mut mem_pct = 0u32;
    let n = crate::shell::read_file("/proc/meminfo", &mut mb);
    if n > 0 {
        let t = core::str::from_utf8(&mb[..n as usize]).unwrap_or("");
        let mut total = 0u64;
        let mut avail = 0u64;
        for line in t.split('\n') {
            if line.starts_with("MemTotal:") {
                total = parse_kb(line);
            } else if line.starts_with("MemAvailable:") {
                avail = parse_kb(line);
            }
        }
        if total > 0 {
            mem_pct = ((total - avail) * 100 / total) as u32;
        }
    }
    let mut lb = [0u8; 128];
    let mut load_x10 = 0u32;
    let n2 = crate::shell::read_file("/proc/loadavg", &mut lb);
    if n2 > 0 {
        let t = core::str::from_utf8(&lb[..n2 as usize]).unwrap_or("");
        let mut v = 0u32;
        let mut frac = 0u32;
        let mut seen_dot = false;
        for c in t.bytes() {
            if c == b' ' {
                break;
            }
            if c == b'.' {
                seen_dot = true;
                continue;
            }
            if c >= b'0' && c <= b'9' {
                if !seen_dot {
                    v = v * 10 + (c - b'0') as u32;
                } else if frac == 0 {
                    frac = (c - b'0') as u32;
                }
            }
        }
        load_x10 = v * 10 + frac;
    }
    let mut ub = [0u8; 64];
    let mut up_min = 0u32;
    let n3 = crate::shell::read_file("/proc/uptime", &mut ub);
    if n3 > 0 {
        let t = core::str::from_utf8(&ub[..n3 as usize]).unwrap_or("");
        let mut secs = 0u32;
        for c in t.bytes() {
            if c == b'.' || c == b' ' {
                break;
            }
            if c >= b'0' && c <= b'9' {
                secs = secs * 10 + (c - b'0') as u32;
            }
        }
        up_min = secs / 60;
    }
    STATS = (mem_pct, load_x10, up_min);
    STATS
}

/// System Monitor window: live RAM / LOAD / UPTIME bars + kernel info.
unsafe fn draw_sysmon(w: &Win) {
    let (mem_pct, load_x10, up_min) = sys_stats();
    let mut y = w.y + 44;
    fb_text(w.x + 12, y, "SYSTEM MONITOR", 1, c_amber().0, c_amber().1, c_amber().2);
    y += 22;
    fb_text(w.x + 12, y, "RAM", 1, c_text().0, c_text().1, c_text().2);
    draw_bar(w.x + 70, y + 2, w.w - 100, 8, mem_pct);
    fb_text(w.x + w.w - 46, y, "   %", 1, c_dim().0, c_dim().1, c_dim().2);
    let mut pb = [0u8; 8];
    pb[0] = b'0' + (mem_pct / 10) as u8;
    pb[1] = b'0' + (mem_pct % 10) as u8;
    pb[2] = b'%';
    fb_text(w.x + w.w - 46, y, core::str::from_utf8(&pb[..3]).unwrap_or("0%"), 1, c_text().0, c_text().1, c_text().2);
    y += 24;
    fb_text(w.x + 12, y, "LOAD", 1, c_text().0, c_text().1, c_text().2);
    draw_bar(w.x + 70, y + 2, w.w - 100, 8, if load_x10 > 100 { 100 } else { load_x10 });
    y += 24;
    let mut tb = [0u8; 16];
    tb[0] = b'0' + (up_min / 60 / 10) as u8;
    tb[1] = b'0' + ((up_min / 60) % 10) as u8;
    tb[2] = b'h';
    tb[3] = b' ';
    tb[4] = b'0' + ((up_min % 60) / 10) as u8;
    tb[5] = b'0' + ((up_min % 60) % 10) as u8;
    tb[6] = b'm';
    fb_text(w.x + 12, y, "UPTIME", 1, c_text().0, c_text().1, c_text().2);
    fb_text(w.x + 70, y, core::str::from_utf8(&tb[..7]).unwrap_or("0h 00m"), 1, c_text().0, c_text().1, c_text().2);
    y += 24;
    fb_text(w.x + 12, y, "kernel  7.3.11-ZIKOS", 1, c_dim().0, c_dim().1, c_dim().2);
    y += 14;
    fb_text(w.x + 12, y, "shell   zik-sh (no_std, no_libc)", 1, c_dim().0, c_dim().1, c_dim().2);
    y += 14;
    fb_text(w.x + 12, y, "server  ZikD  wm  ZikWM (Noor)", 1, c_dim().0, c_dim().1, c_dim().2);
}

/// About ZikriyonOS panel (Cosmic): system widget pe click.
unsafe fn draw_about() {
    let pw = 520u32;
    let ph = 300u32;
    let px = (FB_W - pw) / 2;
    let py = 160u32;
    fb_rect(px + 6, py + 8, pw, ph, 4, 4, 12);
    fb_rect(px, py, pw, ph, 24, 18, 60);
    fb_rect(px, py, pw, 2, c_indigo().0, c_indigo().1, c_indigo().2);
    fb_ppm(px + 20, py + 20, 2, "/usr/share/zikos/logo.ppm");
    fb_text(px + 200, py + 24, "ZikriyonOS 32.0.0", 2, c_text().0, c_text().1, c_text().2);
    fb_text(px + 200, py + 60, "Cosmic Edition", 1, c_amber().0, c_amber().1, c_amber().2);
    let u = crate::sys::uname();
    fb_text(px + 20, py + 140, "Kernel", 1, c_dim().0, c_dim().1, c_dim().2);
    fb_text(px + 110, py + 140, core::str::from_utf8(cstr_bytes(&u.release)).unwrap_or("7.3.11-ZIKOS"), 1, c_text().0, c_text().1, c_text().2);
    fb_text(px + 20, py + 162, "Machine", 1, c_dim().0, c_dim().1, c_dim().2);
    fb_text(px + 110, py + 162, core::str::from_utf8(cstr_bytes(&u.machine)).unwrap_or("x86_64"), 1, c_text().0, c_text().1, c_text().2);
    fb_text(px + 20, py + 184, "Hostname", 1, c_dim().0, c_dim().1, c_dim().2);
    fb_text(px + 110, py + 184, core::str::from_utf8(cstr_bytes(&u.nodename)).unwrap_or("ZIKOS"), 1, c_text().0, c_text().1, c_text().2);
    fb_text(px + 20, py + 206, "Init", 1, c_dim().0, c_dim().1, c_dim().2);
    fb_text(px + 110, py + 206, "zik-init (Rust, static, no_std/no_libc)", 1, c_text().0, c_text().1, c_text().2);
    fb_text(px + 20, py + 228, "Display", 1, c_dim().0, c_dim().1, c_dim().2);
    fb_text(px + 110, py + 228, "ZikD + ZikWM (Noor) - fbdev framebuffer", 1, c_text().0, c_text().1, c_text().2);
    fb_text(px + 20, py + 262, "Esc / click = band", 1, c_dim().0, c_dim().1, c_dim().2);
}

fn cstr_bytes(b: &[u8]) -> &[u8] {
    let mut n = 0usize;
    while n < b.len() && b[n] != 0 {
        n += 1;
    }
    &b[..n]
}

/// Power menu (Cosmic): clock pill pe click -> Shut down / Restart / Cancel.
const POWER_ITEMS: [&str; 3] = ["Shut down", "Restart", "Cancel"];

unsafe fn draw_power() {
    let pw = 300u32;
    let ph = 196u32;
    let px = (FB_W - pw) / 2;
    let py = 120u32;
    fb_rect(px + 5, py + 6, pw, ph, 4, 4, 12);
    fb_rect(px, py, pw, ph, 24, 18, 60);
    fb_rect(px, py, pw, 2, c_amber().0, c_amber().1, c_amber().2);
    fb_text(px + 18, py + 16, "Power", 2, c_text().0, c_text().1, c_text().2);
    fb_text(px + 18, py + 44, "ZikriyonOS 7.1.0", 1, c_dim().0, c_dim().1, c_dim().2);
    let mut i = 0usize;
    while i < 3 {
        let iy = py + 70 + i as u32 * 36;
        let sel = i == POWER_SEL;
        fb_rect(px + 14, iy, pw - 28, 30, if sel { 60 } else { 30 }, if sel { 46 } else { 24 }, if sel { 120 } else { 74 });
        fb_text(px + 30, iy + 10, POWER_ITEMS[i], 1, if sel { 255 } else { c_text().0 }, if sel { 255 } else { c_text().1 }, if sel { 255 } else { c_text().2 });
        i += 1;
    }
}

unsafe fn power_choose() {
    match POWER_SEL {
        0 => { POWER = false; crate::shell::run("poweroff"); }
        1 => { POWER = false; crate::shell::run("reboot"); }
        _ => { POWER = false; }
    }
    draw_all();
}

/// Shortcut keys overlay (F12).
unsafe fn draw_keys() {
    let px = (FB_W - 520) / 2;
    let py = 120u32;
    let pw = 520u32;
    let lines = [
        "F1   launcher (apps, type to search)",
        "F2   save (editor)",
        "F3   workspace overview",
        "F4   close the focused window",
        "F5   maximise / restore",
        "F6   Zikriyon Store",
        "F7   Zinkyte browser",
        "F8   installer wizard (install to /dev/vda)",
        "F12  this help (close: F12 / Esc)",
        "Tab  focus next window",
        "Alt+Tab  task switcher",
        "Alt+Left/Right  snap to half, Alt+Up maximise",
        "double-click title bar = maximise / restore",
        "drag window to screen edge = snap",
        "dock clock = calendar, QS = quick settings",
        "mouse  drag title = move, corner = resize",
        "Esc / q (terminal not focused) = quit desktop",
    ];
    let ph = lines.len() as u32 * 16 + 44;
    fb_rect(px + 5, py + 6, pw, ph, 4, 4, 10);
    fb_rect(px, py, pw, ph, 18, 16, 36);
    fb_rect(px, py, pw, 2, c_amber().0, c_amber().1, c_amber().2);
    fb_text(px + 12, py + 10, "ZikriyonOS shortcut keys", 1, c_amber().0, c_amber().1, c_amber().2);
    let mut i = 0usize;
    let mut ly = py + 30;
    while i < lines.len() {
        fb_text(px + 14, ly, lines[i], 1, c_text().0, c_text().1, c_text().2);
        ly += 16;
        i += 1;
    }
}

/// The desktop right-click menu.
unsafe fn draw_cc_text() {
    let pw = 170u32;
    let ph = 3 * 28 + 12;
    fb_rect(CTX_X + 4, CTX_Y + 5, pw, ph, 4, 4, 10);
    fb_rect(CTX_X, CTX_Y, pw, ph, 24, 22, 48);
    fb_rect(CTX_X, CTX_Y, pw, 2, c_amber().0, c_amber().1, c_amber().2);
    let mut i = 0usize;
    while i < 3 {
        let iy = CTX_Y + 12 + i as u32 * 28;
        if i == CTX_SEL {
            fb_rect(CTX_X + 5, iy - 3, pw - 10, 24, 44, 38, 88);
        }
        fb_text(CTX_X + 14, iy + 4, CTX_ITEMS[i], 1, c_text().0, c_text().1, c_text().2);
        i += 1;
    }
}

unsafe fn ctx_choose() {
    match CTX_SEL {
        0 => {
            CLOSED[0] = false;
            MINI[0] = false;
            FOCUS = 0;
        }
        1 => {
            files_load("/etc");
            CLOSED[3] = false;
            MINI[3] = false;
            FOCUS = 3;
        }
        _ => {}
    }
    CTX = false;
}

unsafe fn draw_files_body(w: &Win) {
    // sidebar: quick locations
    fb_rect(w.x, w.y + 30, 64, w.h - 30, 26, 22, 58);
    fb_rect(w.x + 64, w.y + 30, 1, w.h - 30, 60, 56, 110);
    let names = ["Home", "Root", "/etc", "/tmp"];
    let mut k = 0usize;
    while k < 4 {
        let sy = w.y + 38 + k as u32 * 18;
        fb_text(w.x + 8, sy, names[k], 1, c_text().0, c_text().1, c_text().2);
        k += 1;
    }
    let mut ly = w.y + 42;
    let mut i = 0usize;
    while i < FILE_N {
        if i == FILE_SEL {
            fb_rect(w.x + 70, ly - 3, w.w - 76, 14, 44, 38, 88);
        }
        if let Ok(t) = core::str::from_utf8(&FILE_LINES[i][..FILE_LEN[i]]) {
            fb_text(w.x + 76, ly, t, 1, c_text().0, c_text().1, c_text().2);
        }
        ly += 14;
        i += 1;
    }
}

/// Enter on the selected files entry: open a directory (list it).
unsafe fn files_enter() {
    if FILE_SEL >= FILE_N {
        return;
    }
    let name = core::str::from_utf8(&FILE_LINES[FILE_SEL][..FILE_LEN[FILE_SEL]]).unwrap_or("");
    let mut nb = [0u8; 80];
    let pl = FILE_PATH_LEN;
    let mut k = 0usize;
    nb[..pl].copy_from_slice(&FILE_PATH[..pl]);
    k = pl;
    if k + name.len() + 2 < 79 {
        if !(k == 1 && nb[0] == b'/') {
            nb[k] = b'/';
            k += 1;
        }
        nb[k..k + name.len()].copy_from_slice(name.as_bytes());
        k += name.len();
    }
    let path = core::str::from_utf8(&nb[..k]).unwrap_or("");
    if name == ".." {
        // go up one directory
        let mut up = [0u8; 80];
        let mut ul = 0usize;
        let mut last = 0usize;
        let mut i = 0usize;
        while i < pl {
            if FILE_PATH[i] == b'/' {
                last = i;
            }
            i += 1;
        }
        if last == 0 {
            up[0] = b'/';
            ul = 1;
        } else {
            up[..last].copy_from_slice(&FILE_PATH[..last]);
            ul = last;
        }
        let ups = core::str::from_utf8(&up[..ul]).unwrap_or("/");
        files_load(ups);
        return;
    }
    let pb = PathBuf::from(path);
    let fd = openat(pb.as_ptr(), O_RDONLY | O_DIRECTORY, 0);
    if fd >= 0 {
        close(fd);
        files_load(path);
        return;
    }
    // not a directory: show the file in the viewer
    view_file(path, name);
}

/// Build the settings window body from the live system: hostname, timezone, autostart.
unsafe fn settings_build() {
    let mut b = [0u8; 256];
    let mut n = 0usize;
    let mut push = |t: &str, n: &mut usize| {
        for &c in t.as_bytes() {
            if *n + 1 < b.len() {
                b[*n] = c;
                *n += 1;
            }
        }
    };
    push("PERSONALIZATION", &mut n);
    push("\n", &mut n);
    // gui autostart (toggle 1)
    let ap = PathBuf::from("/etc/autogui");
    let fd = openat(ap.as_ptr(), O_RDONLY, 0);
    let on = fd >= 0;
    if fd >= 0 {
        close(fd);
    }
    push("gui autostart: ", &mut n);
    push(if on { "on" } else { "off" }, &mut n);
    push("\n", &mut n);
    // timezone (toggle 2)
    let mut tz = [0u8; 32];
    let t = crate::shell::read_file("/etc/timezone", &mut tz);
    let ts = if t > 0 { core::str::from_utf8(&tz[..t as usize]).unwrap_or("+00:00").trim() } else { "+00:00" };
    push("timezone: ", &mut n);
    push(ts, &mut n);
    push("\n", &mut n);
    // wallpaper (toggle 3)
    push("wallpaper: ", &mut n);
    push(WP_NAMES[WP % 3], &mut n);
    push("\n", &mut n);
    // read-only info
    let mut hn = [0u8; 64];
    let h = crate::shell::read_file("/proc/sys/kernel/hostname", &mut hn);
    let hs = if h > 0 { core::str::from_utf8(&hn[..h as usize]).unwrap_or("ZIKOS").trim() } else { "ZIKOS" };
    push("hostname: ", &mut n);
    push(hs, &mut n);
    push("\n", &mut n);
    push("version: ZikriyonOS 32.0.0", &mut n);
    push("\n", &mut n);
    push("display: ZikD / ZikWM (Noor)", &mut n);
    push("\n", &mut n);
    SET_LEN = n;
    SET_BODY[..n].copy_from_slice(&b[..n]);
    // point the settings window at the buffer (static storage -> 'static is valid)
    let txt: &'static str = core::str::from_utf8(core::slice::from_raw_parts(SET_BODY.as_ptr(), SET_LEN)).unwrap_or("");
    WINS[4].body = txt;
}

/// Enter on a settings row: toggle autostart, cycle timezone, cycle wallpaper.
unsafe fn settings_toggle() {
    if SET_SEL == 0 {
        let ap = PathBuf::from("/etc/autogui");
        let fd = openat(ap.as_ptr(), O_RDONLY, 0);
        if fd >= 0 {
            close(fd);
            unlink(ap.as_ptr());
        } else {
            let w = openat(ap.as_ptr(), O_WRONLY | O_CREAT | O_TRUNC, 0o644);
            if w >= 0 {
                close(w);
            }
        }
    } else if SET_SEL == 1 {
        let mut tz = [0u8; 32];
        let t = crate::shell::read_file("/etc/timezone", &mut tz);
        let cur = if t > 0 { core::str::from_utf8(&tz[..t as usize]).unwrap_or("+05:30").trim() } else { "+05:30" };
        let mut idx = 0usize;
        let mut i = 0usize;
        while i < 5 {
            if TZ_LIST[i] == cur {
                idx = i;
            }
            i += 1;
        }
        let next = TZ_LIST[(idx + 1) % 5];
        let p = PathBuf::from("/etc/timezone");
        let fd = openat(p.as_ptr(), O_WRONLY | O_CREAT | O_TRUNC, 0o644);
        if fd >= 0 {
            let mut buf = [0u8; 16];
            let mut k = 0usize;
            for &c in next.as_bytes() {
                buf[k] = c;
                k += 1;
            }
            buf[k] = b'\n';
            k += 1;
            write(fd, buf.as_ptr(), k);
            close(fd);
        }
    } else if SET_SEL == 2 {
        WP = (WP + 1) % 3;
    }
    settings_build();
}

/// Editor window: the note text (wrapped at 30 chars per line).
unsafe fn draw_notes_body(w: &Win) {
    let mut ly = w.y + 42;
    let mut col = 0usize;
    let mut line_start = 0usize;
    let mut i = 0usize;
    while i < NOTE_LEN {
        let c = NOTE[i];
        if c == b'\n' || col >= 30 {
            if let Ok(t) = core::str::from_utf8(&NOTE[line_start..i]) {
                fb_text(w.x + 12, ly, t, 1, c_text().0, c_text().1, c_text().2);
            }
            ly += 14;
            line_start = i;
            col = 0;
            if c == b'\n' {
                line_start = i + 1;
                i += 1;
                continue;
            }
        }
        col += 1;
        i += 1;
    }
    if line_start < NOTE_LEN {
        if let Ok(t) = core::str::from_utf8(&NOTE[line_start..NOTE_LEN]) {
            fb_text(w.x + 12, ly, t, 1, c_text().0, c_text().1, c_text().2);
        }
    }
    fb_rect(w.x + 12 + col as u32 * 8, ly, 7, 8, c_amber().0, c_amber().1, c_amber().2);
    fb_text(w.x + 12, w.y + w.h - 18, if NOTE_SAVED { "F2: save   (saved)" } else { "F2: save   (unsaved)" }, 1, c_dim().0, c_dim().1, c_dim().2);
}

/// Editor: save the note to /root/notes.txt
unsafe fn notes_save() {
    let p = PathBuf::from("/root/notes.txt");
    let fd = openat(p.as_ptr(), O_WRONLY | O_CREAT | O_TRUNC, 0o644);
    if fd >= 0 {
        write(fd, NOTE.as_ptr(), NOTE_LEN);
        close(fd);
        NOTE_SAVED = true;
    }
}

/// Calc: evaluate a simple expression with + - * / and precedence (integers).
fn calc_eval(s: &str) -> Option<i64> {
    let b = s.as_bytes();
    let mut pos = 0usize;

    fn skip(b: &[u8], pos: &mut usize) {
        while *pos < b.len() && b[*pos] == b' ' {
            *pos += 1;
        }
    }
    fn num(b: &[u8], pos: &mut usize) -> Option<i64> {
        skip(b, pos);
        let start = *pos;
        while *pos < b.len() && b[*pos] >= b'0' && b[*pos] <= b'9' {
            *pos += 1;
        }
        if *pos == start {
            return None;
        }
        let mut v = 0i64;
        let mut i = start;
        while i < *pos {
            v = v * 10 + (b[i] - b'0') as i64;
            i += 1;
        }
        Some(v)
    }
    fn factor(b: &[u8], pos: &mut usize) -> Option<i64> {
        skip(b, pos);
        if *pos < b.len() && b[*pos] == b'-' {
            *pos += 1;
            return factor(b, pos).map(|v| -v);
        }
        num(b, pos)
    }
    fn term(b: &[u8], pos: &mut usize) -> Option<i64> {
        let mut v = factor(b, pos)?;
        loop {
            skip(b, pos);
            if *pos < b.len() && (b[*pos] == b'*' || b[*pos] == b'/') {
                let op = b[*pos];
                *pos += 1;
                let r = factor(b, pos)?;
                if op == b'*' {
                    v *= r;
                } else {
                    if r == 0 {
                        return None;
                    }
                    v /= r;
                }
            } else {
                return Some(v);
            }
        }
    }
    fn expr(b: &[u8], pos: &mut usize) -> Option<i64> {
        let mut v = term(b, pos)?;
        loop {
            skip(b, pos);
            if *pos < b.len() && (b[*pos] == b'+' || b[*pos] == b'-') {
                let op = b[*pos];
                *pos += 1;
                let r = term(b, pos)?;
                if op == b'+' {
                    v += r;
                } else {
                    v -= r;
                }
            } else {
                return Some(v);
            }
        }
    }
    let v = expr(b, &mut pos)?;
    skip(b, &mut pos);
    if pos == b.len() {
        Some(v)
    } else {
        None
    }
}

/// Calc window: the input line and the result.
unsafe fn draw_calc_body(w: &Win) {
    fb_text(w.x + 12, w.y + 44, ">", 1, c_amber().0, c_amber().1, c_amber().2);
    if let Ok(t) = core::str::from_utf8(&CALC_IN[..CALC_LEN]) {
        fb_text(w.x + 26, w.y + 44, t, 1, c_text().0, c_text().1, c_text().2);
    }
    if let Ok(t) = core::str::from_utf8(&CALC_RES[..CALC_RLEN]) {
        fb_text(w.x + 12, w.y + 70, t, 2, c_amber().0, c_amber().1, c_amber().2);
    }
    fb_text(w.x + 12, w.y + w.h - 18, "0-9 + - * /   Enter =   Esc: clear", 1, c_dim().0, c_dim().1, c_dim().2);
}

/// Calc: evaluate the input line and show the result.
unsafe fn calc_run() {
    let s = core::str::from_utf8(&CALC_IN[..CALC_LEN]).unwrap_or("");
    let mut out = [0u8; 40];
    let mut n = 0usize;
    match calc_eval(s) {
        Some(v) => {
            let mut tmp = [0u8; 24];
            let mut k = 0usize;
            let neg = v < 0;
            let mut u = if neg { -v } else { v } as u64;
            if u == 0 {
                tmp[0] = b'0';
                k = 1;
            } else {
                while u > 0 {
                    tmp[k] = b'0' + (u % 10) as u8;
                    u /= 10;
                    k += 1;
                }
            }
            if neg {
                out[n] = b'-';
                n += 1;
            }
            let mut i = 0usize;
            while i < k {
                out[n] = tmp[k - 1 - i];
                n += 1;
                i += 1;
            }
            out[n] = b'=';
            n += 1;
        }
        None => {
            for &c in b"err" {
                out[n] = c;
                n += 1;
            }
        }
    }
    CALC_RES[..n].copy_from_slice(&out[..n]);
    CALC_RLEN = n;
}

/// Settings window body with the 3 toggle rows highlighted.
unsafe fn draw_settings_body(w: &Win) {
    let mut ly = w.y + 42;
    let mut i = 0usize;
    let text = w.body;
    for line in text.lines() {
        if i >= 6 {
            break;
        }
        if i >= 1 && i <= 3 && (i - 1) == SET_SEL {
            fb_rect(w.x + 6, ly - 3, w.w - 12, 14, 44, 38, 88);
        }
        let col = if i >= 1 && i <= 3 { TEXT } else { DIM };
        fb_text(w.x + 12, ly, line, 1, col.0, col.1, col.2);
        ly += 14;
        i += 1;
    }
    fb_text(w.x + 12, w.y + w.h - 18, "Enter: toggle   Up/Down: select", 1, c_dim().0, c_dim().1, c_dim().2);
}

/// The launcher overlay (opens from the Z emblem or F1).
/// Launcher search: does app `i` match the typed query (case-insensitive prefix)?
fn lq_match(i: usize) -> bool {
    if unsafe { LQLEN } == 0 {
        return true;
    }
    let name = LAUNCH_ITEMS[i].as_bytes();
    let q = unsafe { &LQ[..LQLEN] };
    if name.len() < q.len() {
        return false;
    }
    let mut k = 0usize;
    while k < q.len() {
        let a = name[k] | 0x20;
        let b = q[k] | 0x20;
        if a != b {
            return false;
        }
        k += 1;
    }
    true
}

fn lq_count() -> usize {
    let mut n = 0usize;
    let mut i = 0usize;
    while i < 8 {
        if lq_match(i) {
            n += 1;
        }
        i += 1;
    }
    n
}

/// nth visible (matching) item -> item index (-1 when out of range)
fn lq_nth(n: usize) -> i32 {
    let mut k = 0usize;
    let mut i = 0usize;
    while i < 8 {
        if lq_match(i) {
            if k == n {
                return i as i32;
            }
            k += 1;
        }
        i += 1;
    }
    -1
}

unsafe fn draw_launcher() {
    // Windows 11 style: search field + 2-column tile grid
    let px = 72u32;
    let py = 90u32;
    let pw = 384u32;
    let ph = 4 * 64 + 62;
    fb_rect(px + 5, py + 6, pw, ph, 4, 4, 10);
    fb_rect(px, py, pw, ph, 22, 20, 46);
    fb_rect(px, py, pw, 2, c_amber().0, c_amber().1, c_amber().2);
    fb_text(px + 10, py + 8, "ZikriyonOS — apps", 1, c_amber().0, c_amber().1, c_amber().2);
    // search field
    fb_rect(px + 10, py + 26, pw - 20, 20, 14, 12, 34);
    if LQLEN == 0 {
        fb_text(px + 16, py + 32, "type to search...", 1, c_dim().0, c_dim().1, c_dim().2);
    } else {
        fb_text(px + 16, py + 32, core::str::from_utf8(&LQ[..LQLEN]).unwrap_or(""), 1, c_text().0, c_text().1, c_text().2);
    }
    let mut i = 0usize;
    let mut j = 0usize;
    while i < 8 {
        if lq_match(i) {
            let col = j % 2;
            let row = j / 2;
            let tx = px + 12 + col as u32 * 182;
            let ty = py + 56 + row as u32 * 64;
            let sel = i == LAUNCH_SEL;
            fb_rect(tx, ty, 172, 56, if sel { 62 } else { 32 }, if sel { 48 } else { 24 }, if sel { 124 } else { 74 });
            if sel {
                fb_rect(tx, ty, 172, 2, c_amber().0, c_amber().1, c_amber().2);
            }
            fb_rect(tx + 10, ty + 12, 32, 32, if sel { 92 } else { 46 }, if sel { 70 } else { 36 }, if sel { 180 } else { 110 });
            fb_text(tx + 22, ty + 22, LAUNCH_ITEMS[i].split_at(1).0, 1, c_text().0, c_text().1, c_text().2);
            fb_text(tx + 50, ty + 22, LAUNCH_ITEMS[i], 1, c_text().0, c_text().1, c_text().2);
            j += 1;
        }
        i += 1;
    }
    if j == 0 {
        fb_text(px + 16, py + 60, "no match", 1, c_dim().0, c_dim().1, c_dim().2);
    }
}

unsafe fn launch_choose() {
    match LAUNCH_SEL {
        0 => {
            CLOSED[0] = false;
            MINI[0] = false;
            FOCUS = 0;
        }
        1 => {
            CLOSED[1] = false;
            MINI[1] = false;
            FOCUS = 1;
        }
        2 => {
            files_load("/etc");
            CLOSED[3] = false;
            MINI[3] = false;
            FOCUS = 3;
        }
        3 => {
            CLOSED[2] = false;
            MINI[2] = false;
            FOCUS = 2;
        }
        4 => {
            settings_build();
            CLOSED[4] = false;
            MINI[4] = false;
            FOCUS = 4;
        }
        5 => {
            CLOSED[5] = false;
            MINI[5] = false;
            FOCUS = 5;
        }
        6 => {
            CLOSED[6] = false;
            MINI[6] = false;
            FOCUS = 6;
        }
        _ => {
            QUIT = true;
        }
    }
    LAUNCHER = false;
}

/// evdev keycode -> character (US layout, lowercase + digits + common punctuation)
fn key_char(code: u16) -> Option<u8> {
    let c = match code {
        2 => b'1', 3 => b'2', 4 => b'3', 5 => b'4', 6 => b'5', 7 => b'6', 8 => b'7', 9 => b'8',
        10 => b'9', 11 => b'0', 12 => b'-', 13 => b'=',
        16 => b'q', 17 => b'w', 18 => b'e', 19 => b'r', 20 => b't', 21 => b'y', 22 => b'u',
        23 => b'i', 24 => b'o', 25 => b'p', 26 => b'[', 27 => b']',
        30 => b'a', 31 => b's', 32 => b'd', 33 => b'f', 34 => b'g', 35 => b'h', 36 => b'j',
        37 => b'k', 38 => b'l', 39 => b';', 40 => b'\'',
        44 => b'z', 45 => b'x', 46 => b'c', 47 => b'v', 48 => b'b', 49 => b'n', 50 => b'm',
        51 => b',', 52 => b'.', 53 => b'/', 57 => b' ',
        _ => return None,
    };
    Some(c)
}

unsafe fn term_push(line: &str) {
    // shift up
    let mut i = 1usize;
    while i < 8 {
        TERM_LINES[i - 1] = TERM_LINES[i];
        TERM_LEN[i - 1] = TERM_LEN[i];
        i += 1;
    }
    let n = if line.len() > 57 { 57 } else { line.len() };
    TERM_LINES[7][..n].copy_from_slice(&line.as_bytes()[..n]);
    TERM_LEN[7] = n;
    if TERM_N < 8 {
        TERM_N += 1;
    }
}

unsafe fn term_run() {
    let cmd = core::str::from_utf8(&TERM_IN[..TERM_INLEN]).unwrap_or("").trim();
    if cmd.is_empty() {
        return;
    }
    let mut echo = [0u8; 64];
    let pre = b"$ ";
    let mut k = 0usize;
    echo[..2].copy_from_slice(pre);
    k = 2;
    let c = cmd.as_bytes();
    let mut i = 0usize;
    while i < c.len() && k < 62 {
        echo[k] = c[i];
        k += 1;
        i += 1;
    }
    term_push(core::str::from_utf8(&echo[..k]).unwrap_or("$"));
    crate::shell::run_capture(cmd, "/tmp/guiterm.out");
    let mut fb = [0u8; 4096];
    let n = crate::shell::read_file("/tmp/guiterm.out", &mut fb);
    if n > 0 {
        let text = core::str::from_utf8(&fb[..n as usize]).unwrap_or("");
        let mut count = 0usize;
        for line in text.lines() {
            let t = line.trim_end_matches('\r');
            if t.is_empty() {
                continue;
            }
            term_push(t);
            count += 1;
            if count >= 6 {
                break;
            }
        }
    }
    TERM_INLEN = 0;
}

/// The terminal window body: the output lines plus the input line.
unsafe fn draw_term_body(w: &Win) {
    let mut ly = w.y + 42;
    let mut i = 8usize.saturating_sub(TERM_N);
    while i < 8 {
        if let Ok(t) = core::str::from_utf8(&TERM_LINES[i][..TERM_LEN[i]]) {
            fb_text(w.x + 12, ly, t, 1, c_text().0, c_text().1, c_text().2);
        }
        ly += 14;
        i += 1;
    }
    // input line with a block cursor
    fb_text(w.x + 12, ly, "$", 1, c_amber().0, c_amber().1, c_amber().2);
    if let Ok(t) = core::str::from_utf8(&TERM_IN[..TERM_INLEN]) {
        fb_text(w.x + 24, ly, t, 1, c_text().0, c_text().1, c_text().2);
    }
    fb_rect(w.x + 24 + TERM_INLEN as u32 * 8, ly, 7, 8, c_amber().0, c_amber().1, c_amber().2);
}

/// Draw the Noor desktop: gradient canvas, left rail, top clock pill.
static mut WALLBUF: [u8; 1280 * 800 * 4] = [0; 1280 * 800 * 4];
static mut WALL_READY: bool = false;
static mut WALL_WP: usize = 99;

unsafe fn draw_desktop() {
    // wallpaper gradient: cached in WALLBUF (recomputed only when the wallpaper changes)
    let need = (FB_W as usize) * (FB_H as usize) * 4;
    if need <= WALLBUF.len() {
        if !WALL_READY || WALL_WP != WP % 3 {
            let stride = (FB_W as usize) * 4;
            let mut y = 0u32;
            while y < FB_H {
                let t = (y * 255 / (FB_H - 1)) as u32;
                let wt = wp_top(WP % 3);
                let wb = wp_bot(WP % 3);
                let r = (wt.0 as u32 * (255 - t) + wb.0 as u32 * t) / 255;
                let g = (wt.1 as u32 * (255 - t) + wb.1 as u32 * t) / 255;
                let b = (wt.2 as u32 * (255 - t) + wb.2 as u32 * t) / 255;
                let row = (y as usize) * stride;
                let mut x = 0usize;
                while x < FB_W as usize {
                    WALLBUF[row + x * 4] = b as u8;
                    WALLBUF[row + x * 4 + 1] = g as u8;
                    WALLBUF[row + x * 4 + 2] = r as u8;
                    WALLBUF[row + x * 4 + 3] = 255;
                    x += 1;
                }
                y += 1;
            }
            WALL_READY = true;
            WALL_WP = WP % 3;
        }
        // blit the cached wallpaper into the current target (back buffer or FB)
        let dst = if !crate::fb::FB_TARGET.is_null() { crate::fb::FB_TARGET } else { crate::fb::FB };
        if !dst.is_null() {
            core::ptr::copy_nonoverlapping(WALLBUF.as_ptr(), dst, need);
        }
    } else {
        let mut y = 0u32;
        while y < FB_H {
            let t = (y * 255 / (FB_H - 1)) as u32;
            let wt = wp_top(WP % 3);
            let wb = wp_bot(WP % 3);
            let r = (wt.0 as u32 * (255 - t) + wb.0 as u32 * t) / 255;
            let g = (wt.1 as u32 * (255 - t) + wb.1 as u32 * t) / 255;
            let b = (wt.2 as u32 * (255 - t) + wb.2 as u32 * t) / 255;
            fb_rect(0, y, FB_W, 1, r as u8, g as u8, b as u8);
            y += 1;
        }
    }
    // faint Z emblem on the right
    fb_ppm_transparent_black(FB_W.saturating_sub(260), FB_H / 2 - 130, 3, "/usr/share/zikos/logo.ppm");
    // desktop icons: Files, Zinkyte, Settings (double-click / click opens)
    {
        let names = ["Files", "Zinkyte", "Settings"];
        let glyphs = ["F", "Z", "S"];
        let fills = [(37, 99, 235), (124, 58, 237), (5, 150, 105)];
        let mut k = 0usize;
        while k < 3 {
            let ix = 80u32;
            let iy = 96 + k as u32 * 92;
            draw_icon_tile(ix, iy, fills[k], glyphs[k]);
            fb_text(ix - 4, iy + 58, names[k], 1, c_text().0, c_text().1, c_text().2);
            k += 1;
        }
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
    // date next to the clock: "29 Dec"
    let (yy, mo, dd) = crate::shell::civil_from_days(t.div_euclid(86400));
    let _ = yy;
    let months = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    let mname = months[if mo >= 1 && mo <= 12 { (mo - 1) as usize } else { 0 }];
    let mut db = [0u8; 16];
    db[0] = b'0' + (dd / 10) as u8;
    db[1] = b'0' + (dd % 10) as u8;
    db[2] = b' ';
    let mb = mname.as_bytes();
    db[3..6].copy_from_slice(&mb[..3]);
    let date = core::str::from_utf8(&db[..6]).unwrap_or("-- ---");
    draw_widgets(clock, date);
}

/// Cosmic Edition desktop widgets (right side): clock card + system card.
unsafe fn draw_widgets(clock: &str, date: &str) {
    let cw = 236u32;
    let cx = FB_W.saturating_sub(cw + 24);
    let card = if THEME_DARK { (26, 20, 62) } else { (255, 255, 255) };
    let edge = if THEME_DARK { (72, 64, 112) } else { (203, 213, 225) };
    let shadow = if THEME_DARK { (4, 4, 14) } else { (148, 163, 184) };
    // --- clock + date card ---
    fb_rect(cx + 3, 23, cw, 92, shadow.0, shadow.1, shadow.2);
    fb_rect(cx, 20, cw, 92, card.0, card.1, card.2);
    draw_outline(cx, 20, cw, 92, edge);
    fb_text(cx + 16, 34, clock, 3, c_text().0, c_text().1, c_text().2);
    fb_text(cx + 16, 82, date, 1, c_dim().0, c_dim().1, c_dim().2);
    fb_text(cx + 120, 82, "ZikriyonOS", 1, c_amber().0, c_amber().1, c_amber().2);
    // --- system card: RAM %, load, uptime ---
    let sy = 124u32;
    fb_rect(cx + 3, sy + 3, cw, 104, shadow.0, shadow.1, shadow.2);
    fb_rect(cx, sy, cw, 104, card.0, card.1, card.2);
    draw_outline(cx, sy, cw, 104, edge);
    let mut mb = [0u8; 512];
    let mut mem_pct = 0u32;
    let n = crate::shell::read_file("/proc/meminfo", &mut mb);
    if n > 0 {
        let t = core::str::from_utf8(&mb[..n as usize]).unwrap_or("");
        let mut total = 0u64;
        let mut avail = 0u64;
        for line in t.split('\n') {
            if line.starts_with("MemTotal:") {
                total = parse_kb(line);
            } else if line.starts_with("MemAvailable:") {
                avail = parse_kb(line);
            }
        }
        if total > 0 {
            mem_pct = ((total - avail) * 100 / total) as u32;
        }
    }
    let mut lb = [0u8; 128];
    let mut load_x10 = 0u32;
    let n2 = crate::shell::read_file("/proc/loadavg", &mut lb);
    if n2 > 0 {
        let t = core::str::from_utf8(&lb[..n2 as usize]).unwrap_or("");
        let mut v = 0u32;
        let mut frac = 0u32;
        let mut seen_dot = false;
        for c in t.bytes() {
            if c == b' ' {
                break;
            }
            if c == b'.' {
                seen_dot = true;
                continue;
            }
            if c >= b'0' && c <= b'9' {
                if !seen_dot {
                    v = v * 10 + (c - b'0') as u32;
                } else if frac == 0 {
                    frac = (c - b'0') as u32;
                }
            }
        }
        load_x10 = v * 10 + frac;
    }
    let mut ub = [0u8; 64];
    let mut up_min = 0u32;
    let n3 = crate::shell::read_file("/proc/uptime", &mut ub);
    if n3 > 0 {
        let t = core::str::from_utf8(&ub[..n3 as usize]).unwrap_or("");
        let mut secs = 0u32;
        for c in t.bytes() {
            if c == b'.' || c == b' ' {
                break;
            }
            if c >= b'0' && c <= b'9' {
                secs = secs * 10 + (c - b'0') as u32;
            }
        }
        up_min = secs / 60;
    }
    fb_text(cx + 14, sy + 12, "SYSTEM", 1, c_dim().0, c_dim().1, c_dim().2);
    fb_text(cx + 14, sy + 30, "RAM", 1, c_text().0, c_text().1, c_text().2);
    draw_bar(cx + 60, sy + 32, 130, 8, mem_pct);
    fb_text(cx + 14, sy + 52, "LOAD", 1, c_text().0, c_text().1, c_text().2);
    draw_bar(cx + 60, sy + 54, 130, 8, if load_x10 > 100 { 100 } else { load_x10 });
    let mut tb2 = [0u8; 24];
    tb2[0] = b'0' + (up_min / 60 / 10) as u8;
    tb2[1] = b'0' + ((up_min / 60) % 10) as u8;
    tb2[2] = b'h';
    tb2[3] = b' ';
    tb2[4] = b'0' + ((up_min % 60) / 10) as u8;
    tb2[5] = b'0' + ((up_min % 60) % 10) as u8;
    tb2[6] = b'm';
    fb_text(cx + 14, sy + 76, "UPTIME", 1, c_text().0, c_text().1, c_text().2);
    fb_text(cx + 90, sy + 76, core::str::from_utf8(&tb2[..7]).unwrap_or("0h 00m"), 1, c_dim().0, c_dim().1, c_dim().2);
}

unsafe fn draw_outline(x: u32, y: u32, w: u32, h: u32, color: (u8, u8, u8)) {
    fb_rect(x, y, w, 1, color.0, color.1, color.2);
    fb_rect(x, y + h - 1, w, 1, color.0, color.1, color.2);
    fb_rect(x, y, 1, h, color.0, color.1, color.2);
    fb_rect(x + w - 1, y, 1, h, color.0, color.1, color.2);
}

unsafe fn draw_icon_tile(x: u32, y: u32, base: (u8, u8, u8), glyph: &str) {
    let insets = [3u32, 2, 1, 1, 0, 0, 0, 0];
    let mut row = 0u32;
    while row < 56 {
        let edge = if row < 8 { row } else if row >= 48 { 55 - row } else { 8 };
        let inset = insets[if edge < 8 { edge as usize } else { 7 }];
        fb_rect(x + 3 + inset, y + 4 + row, 52 - inset * 2, 1, 92, 108, 132);
        row += 1;
    }
    row = 0;
    while row < 52 {
        let edge = if row < 8 { row } else if row >= 44 { 51 - row } else { 8 };
        let inset = insets[if edge < 8 { edge as usize } else { 7 }];
        fb_rect(x + inset, y + row, 52 - inset * 2, 1, 25, 48, 87);
        row += 1;
    }
    row = 0;
    while row < 50 {
        let edge = if row < 7 { row } else if row >= 43 { 49 - row } else { 8 };
        let inset = insets[if edge < 8 { edge as usize } else { 7 }];
        let lighten = if row < 18 { 18 - row } else { 0 };
        let darken = if row > 38 { (row - 38) / 2 } else { 0 };
        let r = (base.0 as u32 + lighten).saturating_sub(darken).min(255) as u8;
        let g = (base.1 as u32 + lighten).saturating_sub(darken).min(255) as u8;
        let b = (base.2 as u32 + lighten).saturating_sub(darken).min(255) as u8;
        fb_rect(x + 1 + inset, y + 1 + row, 50 - inset * 2, 1, r, g, b);
        row += 1;
    }
    fb_rect(x + 7, y + 6, 38, 1, 255, 255, 255);
    fb_text(x + 18, y + 16, glyph, 2, 255, 255, 255);
}

fn parse_kb(line: &str) -> u64 {
    let mut v = 0u64;
    for c in line.bytes() {
        if c >= b'0' && c <= b'9' {
            v = v * 10 + (c - b'0') as u64;
        }
    }
    v
}

/// Horizontal progress bar (0..=100).
unsafe fn draw_bar(x: u32, y: u32, w: u32, h: u32, pct: u32) {
    fb_rect(x, y, w, h, 40, 34, 80);
    let fill = w * (if pct > 100 { 100 } else { pct }) / 100;
    fb_rect(x, y, fill, h, c_amber().0, c_amber().1, c_amber().2);
}

/// Aero-style window frame with a soft title gradient and multi-step shadow.
unsafe fn draw_window(idx: usize, focused: bool) {
    let w = &WINS[idx];
    let cut = 16u32;
    let hh = if MINI[idx] { 30 } else { w.h };
    // The full-frame compositor redraws this expanded shadow area on every move.
    fb_rect(w.x.saturating_sub(3), w.y.saturating_sub(1), w.w + 6, hh + 5, 217, 225, 236);
    fb_rect(w.x.saturating_sub(2), w.y + 1, w.w + 4, hh + 5, 207, 217, 231);
    fb_rect(w.x + 1, w.y + 3, w.w + 2, hh + 3, 197, 209, 225);
    // body
    fb_rect(w.x, w.y, w.w, hh, c_winbg().0, c_winbg().1, c_winbg().2);
    let (title_top, title_bottom) = if THEME_DARK {
        ((42, 34, 84), (28, 24, 60))
    } else if focused {
        ((232, 242, 255), (207, 226, 249))
    } else {
        ((248, 250, 252), (232, 239, 247))
    };
    // Soft Aero blue for the active title bar; inactive windows stay neutral.
    {
        let mut gy = 0u32;
        while gy < 30 {
            let span = 29;
            let mix = |top: u8, bottom: u8| {
                (top as u32 * (span - gy) + bottom as u32 * gy) / span
            };
            fb_rect(w.x, w.y + gy, w.w, 1, mix(title_top.0, title_bottom.0) as u8, mix(title_top.1, title_bottom.1) as u8, mix(title_top.2, title_bottom.2) as u8);
            gy += 1;
        }
    }
    fb_rect(w.x + 1, w.y + 1, w.w.saturating_sub(2), 1, 255, 255, 255);
    fb_rect(w.x + 1, w.y + 30, w.w.saturating_sub(2), 1, 203, 213, 225);
    if w.title.starts_with("files") {
        let pre: &[u8] = "files \u{2014} ".as_bytes();
        let mut tb = [0u8; 80];
        let mut tl = 0usize;
        for &c in pre {
            tb[tl] = c;
            tl += 1;
        }
        let pl = FILE_PATH_LEN;
        let mut i = 0usize;
        while i < pl && tl < 78 {
            tb[tl] = FILE_PATH[i];
            tl += 1;
            i += 1;
        }
        TITLE_BUF[..tl].copy_from_slice(&tb[..tl]);
        let t = core::str::from_utf8(&TITLE_BUF[..tl]).unwrap_or("files");
        fb_text(w.x + 10, w.y + 11, t, 1, c_text().0, c_text().1, c_text().2);
    } else {
        fb_text(w.x + 10, w.y + 11, w.title, 1, c_text().0, c_text().1, c_text().2);
    }
    // Crisp one-pixel frame and standard minimise/maximise/close controls.
    let bcol = if THEME_DARK { (72, 64, 112) } else { (203, 213, 225) };
    draw_outline(w.x, w.y, w.w, hh, bcol);
    let bx = w.x + w.w - cut - 22;
    let mx = bx - 20;
    let zx = mx - 20;
    draw_title_button(zx, w.y + 8, 0);
    draw_title_button(mx, w.y + 8, 1);
    draw_title_button(bx, w.y + 8, 2);
    if MINI[idx] {
        return;
    }
    // editor window
    if w.title == "notes" {
        draw_notes_body(w);
        return;
    }
    // calculator window
    if w.title == "calc" {
        draw_calc_body(w);
        return;
    }
    // settings window: interactive rows
    if w.title == "settings" {
        draw_settings_body(w);
        return;
    }
    // files window: directory listing
    if w.title.starts_with("files") {
        draw_files_body(w);
        return;
    }
    // terminal window draws its own live content
    if w.title == "zik-sh — terminal" {
        draw_term_body(w);
        return;
    }
    if w.title == "system" {
        draw_sysmon(w);
        return;
    }
    // body text (one line per \n)
    let mut ly = w.y + 42;
    let mut start = 0usize;
    let b = w.body.as_bytes();
    let mut i = 0usize;
    while i <= b.len() {
        if i == b.len() || b[i] == b'\n' {
            if let Ok(line) = core::str::from_utf8(&b[start..i]) {
                fb_text(w.x + 12, ly, line, 1, c_text().0, c_text().1, c_text().2);
            }
            ly += 14;
            start = i + 1;
        }
        i += 1;
    }
}

unsafe fn draw_title_button(x: u32, y: u32, kind: u8) {
    let fill = if THEME_DARK {
        (49, 42, 82)
    } else if kind == 2 {
        (254, 226, 226)
    } else {
        (255, 255, 255)
    };
    let edge = if THEME_DARK { (100, 92, 132) } else { (148, 163, 184) };
    let glyph = if kind == 2 && !THEME_DARK { (153, 27, 27) } else { c_text() };
    fb_rect(x, y, 14, 14, fill.0, fill.1, fill.2);
    draw_outline(x, y, 14, 14, edge);
    if kind == 0 {
        fb_rect(x + 4, y + 9, 6, 1, glyph.0, glyph.1, glyph.2);
    } else if kind == 1 {
        fb_rect(x + 4, y + 4, 6, 6, glyph.0, glyph.1, glyph.2);
        fb_rect(x + 5, y + 5, 4, 4, fill.0, fill.1, fill.2);
    } else {
        let mut i = 0u32;
        while i < 6 {
            fb_put(x + 4 + i, y + 4 + i, glyph.0, glyph.1, glyph.2);
            fb_put(x + 9 - i, y + 4 + i, glyph.0, glyph.1, glyph.2);
            i += 1;
        }
    }
}

/// Move window IDX to the top of the z-order and focus it.
unsafe fn raise_window(idx: usize) {
    let mut out = [0usize; 7];
    let mut k = 0usize;
    let mut i = 0usize;
    while i < 7 {
        if ORDER[i] != idx {
            out[k] = ORDER[i];
            k += 1;
        }
        i += 1;
    }
    out[6] = idx;
    ORDER = out;
    FOCUS = idx;
}

/// Toggle maximise for window IDX (fills the area right of the rail).
unsafe fn toggle_max(idx: usize) {
    if MAXED[idx] {
        let (x, y, w, h) = SAVE_RECT[idx];
        WINS[idx].x = x;
        WINS[idx].y = y;
        WINS[idx].w = w;
        WINS[idx].h = h;
        MAXED[idx] = false;
    } else {
        SAVE_RECT[idx] = (WINS[idx].x, WINS[idx].y, WINS[idx].w, WINS[idx].h);
        WINS[idx].x = 62;
        WINS[idx].y = 0;
        WINS[idx].w = FB_W - 62;
        WINS[idx].h = FB_H;
        MAXED[idx] = true;
        MINI[idx] = false;
    }
}

unsafe fn draw_now() {
    // draw into the back buffer (no flicker), then blit
    if BACK.is_null() {
        let p = mmap(0, FB_LEN, 3, 0x22, -1, 0); // PROT_READ|WRITE, MAP_PRIVATE|ANONYMOUS
        if p > 0 {
            BACK = p as *mut u8;
        }
    }
    if !BACK.is_null() {
        crate::fb::FB_TARGET = BACK;
    }
    draw_desktop();
    // windows in z-order (bottom -> top); the focused one last
    let mut i = 0usize;
    while i < 7 {
        let idx = ORDER[i];
        if !CLOSED[idx] {
            draw_window(idx, idx == FOCUS);
        }
        i += 1;
    }
    // status line (bottom-left)
    fb_text(72, FB_H - 18, "ZikD  ZikWM (Noor)   Tab: focus  F1: apps  F4: close  F5: maximise  drag/corner: move/resize  Esc: quit", 1, c_dim().0, c_dim().1, c_dim().2);
    if LAUNCHER {
        draw_launcher();
    }
    if CTX {
        draw_cc_text();
    }
    if VIEW {
        draw_view();
    }
    if KEYS {
        draw_keys();
    }
    if POWER {
        draw_power();
    }
    if ABOUT {
        draw_about();
    }
    draw_qs_btn();
    draw_bell_btn();
    draw_dock();
    if QS {
        draw_qs();
    }
    if NOTIF {
        draw_notif();
    }
    if CAL {
        draw_cal();
    }
    if INST {
        draw_inst();
    }
    if OV {
        draw_ov();
    }
    if STORE {
        draw_store();
    }
    if ZK {
        draw_zk();
    }
    // mouse cursor: classic arrow with a dark outline + drop shadow (3D look)
    let cx = CUR_X;
    let cy = CUR_Y;
    const CURSOR: [&str; 17] = [
        "X...........",
        "XX..........",
        "X#X.........",
        "X##X........",
        "X###X.......",
        "X####X......",
        "X#####X.....",
        "X######X....",
        "X#######X...",
        "X########X..",
        "X#########X.",
        "X##########X",
        "X#####XXXXX.",
        "X##X##X.....",
        "X#X.X##X....",
        "XX..X##X....",
        "X....X##X...",
    ];
    // drop shadow first (offset +2,+2)
    let mut r = 0usize;
    while r < CURSOR.len() {
        let row = CURSOR[r].as_bytes();
        let mut c = 0usize;
        while c < row.len() {
            if row[c] == b'X' || row[c] == b'#' {
                fb_put(cx + c as u32 + 2, cy + r as u32 + 2, 6, 6, 14);
            }
            c += 1;
        }
        r += 1;
    }
    // outline (dark) + fill (white)
    r = 0;
    while r < CURSOR.len() {
        let row = CURSOR[r].as_bytes();
        let mut c = 0usize;
        while c < row.len() {
            if row[c] == b'X' {
                fb_put(cx + c as u32, cy + r as u32, 16, 14, 34);
            } else if row[c] == b'#' {
                fb_put(cx + c as u32, cy + r as u32, 250, 250, 255);
            }
            c += 1;
        }
        r += 1;
    }
    // blit the back buffer to the framebuffer
    if !BACK.is_null() {
        core::ptr::copy_nonoverlapping(BACK, crate::fb::FB, FB_LEN);
        crate::fb::FB_TARGET = core::ptr::null_mut();
    }

}

/// Request a redraw (the loop flushes it once per poll cycle — no per-event full redraws).
unsafe fn draw_all() {
    DRAW_PENDING = true;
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

/// Open the mouse device: the input device whose name contains "mouse".
fn mouse_open() -> isize {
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
            if name.contains("mouse") || name.contains("Mouse") {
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
    -1
}


/// Open the touchscreen / absolute pointer (name contains touch / tablet).
/// Reads the ABS_X / ABS_Y ranges (EVIOCGABS) so raw coordinates can be scaled to the screen.
fn touch_open() -> isize {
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
            let is_touch = name.contains("touch") || name.contains("Touch") || name.contains("TOUCH")
                || name.contains("tablet") || name.contains("Tablet") || name.contains("TABLET");
            if is_touch {
                let mut p = PathBuf::from("/dev/input/event");
                if let Ok(s) = core::str::from_utf8(&d) {
                    p.push(s);
                }
                let fd = unsafe { openat(p.as_ptr(), O_RDONLY | O_NONBLOCK, 0) };
                if fd >= 0 {
                    // struct input_absinfo { value, minimum, maximum, fuzz, flat, resolution }
                    let mut ai = [0u8; 24];
                    if unsafe { ioctl(fd, 0x80184540, ai.as_mut_ptr() as usize) } >= 0 {
                        unsafe {
                            T_MINX = i32::from_le_bytes([ai[4], ai[5], ai[6], ai[7]]);
                            T_MAXX = i32::from_le_bytes([ai[8], ai[9], ai[10], ai[11]]);
                        }
                    }
                    if unsafe { ioctl(fd, 0x80184541, ai.as_mut_ptr() as usize) } >= 0 {
                        unsafe {
                            T_MINY = i32::from_le_bytes([ai[4], ai[5], ai[6], ai[7]]);
                            T_MAXY = i32::from_le_bytes([ai[8], ai[9], ai[10], ai[11]]);
                        }
                    }
                    if unsafe { T_MAXX <= T_MINX } {
                        unsafe { T_MAXX = T_MINX + 1 };
                    }
                    if unsafe { T_MAXY <= T_MINY } {
                        unsafe { T_MAXY = T_MINY + 1 };
                    }
                    return fd;
                }
            }
        }
        i += 1;
    }
    -1
}

// ---------- v5.4.0: ZikDM — the ZikriyonOS login screen ----------

/// ZikDM login screen: user name + password, checked against /etc/passwd.
/// Returns true when the login succeeds (and the shell's current user is set).
pub fn login_screen() -> bool {
    unsafe {
        if !fb_open() {
            crate::shell::put("ZikDM: cannot open /dev/fb0 — GRUB menu se 'VirtualBox / safe graphics 1280x800' chuno\n");
            return false;
        }
        let kfd = evdev_open();
        if kfd < 0 {
            crate::shell::put("ZikDM: no keyboard device\n");
            return false;
        }
        // default user: the first name in /etc/passwd
        let mut user = [0u8; 32];
        let ulen = crate::shell::first_user(&mut user);
        let mut pw = [0u8; 48];
        let mut pwlen = 0usize;
        let mut msg: &str = "Enter password";
        let mut ev = [0u8; 24];
        ioctl(0, 0x4B3A, 1); // KD_GRAPHICS
        loop {
            // ---- draw ----
            draw_dm_bg();
            let uname = core::str::from_utf8(&user[..ulen]).unwrap_or("");
            draw_dm_card(uname, pwlen, msg);
            // ---- input ----
            let mut pf = [PollFd { fd: kfd as i32, events: 1, revents: 0 }];
            let pr = poll(pf.as_mut_ptr(), 1, 500);
            if pr <= 0 {
                continue;
            }
            loop {
                let n = read(kfd, ev.as_mut_ptr(), 24);
                if n < 24 {
                    break;
                }
                let etype = u16::from_le_bytes([ev[16], ev[17]]);
                let code = u16::from_le_bytes([ev[18], ev[19]]);
                let value = i32::from_le_bytes([ev[20], ev[21], ev[22], ev[23]]);
                if etype != 1 || value != 1 {
                    continue;
                }
                if code == 1 {
                    ioctl(0, 0x4B3A, 0);
                    return false;
                }
                if code == 14 {
                    if pwlen > 0 {
                        pwlen -= 1;
                    }
                    continue;
                }
                if code == 28 {
                    let u = core::str::from_utf8(&user[..ulen]).unwrap_or("");
                    let p = core::str::from_utf8(&pw[..pwlen]).unwrap_or("");
                    if crate::shell::passwd_check(u, p) {
                        crate::shell::login_as(u);
                        ioctl(0, 0x4B3A, 0);
                        return true;
                    }
                    pwlen = 0;
                    msg = "Incorrect password — try again";
                    continue;
                }
                if let Some(c) = key_char(code) {
                    if pwlen < 47 {
                        pw[ pwlen] = c;
                        pwlen += 1;
                    }
                }
            }
        }
    }
}

/// ZikDM background: the Noor gradient.
unsafe fn draw_dm_bg() {
    let mut y = 0u32;
    while y < FB_H {
        let t = (y * 255 / (FB_H - 1)) as u32;
        let r = (BG_TOP.0 as u32 * (255 - t) + BG_BOT.0 as u32 * t) / 255;
        let g = (BG_TOP.1 as u32 * (255 - t) + BG_BOT.1 as u32 * t) / 255;
        let b = (BG_TOP.2 as u32 * (255 - t) + BG_BOT.2 as u32 * t) / 255;
        fb_rect(0, y, FB_W, 1, r as u8, g as u8, b as u8);
        y += 1;
    }
}

/// ZikDM card: the logo, the user, the password dots and a message.
unsafe fn draw_dm_card(user: &str, pwlen: usize, msg: &str) {
    let cw = 420u32;
    let ch = 380u32;
    let cx = (FB_W - cw) / 2;
    let cy = (FB_H - ch) / 2;
    fb_rect(cx + 6, cy + 8, cw, ch, 4, 4, 10);
    fb_rect(cx, cy, cw, ch, 18, 16, 36);
    fb_rect(cx, cy, cw, 2, c_amber().0, c_amber().1, c_amber().2);
    // logo
    fb_ppm(cx + (cw - 160) / 2, cy + 24, 2, "/usr/share/zikos/logo.ppm");
    fb_text(cx + 128, cy + 200, "ZikriyonOS", 2, c_text().0, c_text().1, c_text().2);
    // user row
    fb_text(cx + 40, cy + 250, "user", 1, c_dim().0, c_dim().1, c_dim().2);
    fb_rect(cx + 40, cy + 266, cw - 80, 26, 30, 28, 58);
    fb_text(cx + 50, cy + 275, user, 1, c_text().0, c_text().1, c_text().2);
    // password row: dots
    fb_text(cx + 40, cy + 306, "password", 1, c_dim().0, c_dim().1, c_dim().2);
    fb_rect(cx + 40, cy + 322, cw - 80, 26, 30, 28, 58);
    let mut dx = cx + 50;
    let mut i = 0usize;
    while i < pwlen {
        fb_rect(dx, cy + 332, 8, 8, c_amber().0, c_amber().1, c_amber().2);
        dx += 14;
        i += 1;
    }
    fb_rect(dx, cy + 330, 7, 10, c_text().0, c_text().1, c_text().2); // cursor
    fb_text(cx + 40, cy + 356, msg, 1, c_dim().0, c_dim().1, c_dim().2);
    // Windows 11 style: big clock + date above the card
    let t = realtime_secs();
    let secs = t.rem_euclid(86400);
    let hh = ((secs / 3600) as u32 + 5) % 24;
    let mm = ((secs % 3600) / 60) as u32;
    let mut cb = [0u8; 8];
    cb[0] = b'0' + (hh / 10) as u8;
    cb[1] = b'0' + (hh % 10) as u8;
    cb[2] = b':';
    cb[3] = b'0' + (mm / 10) as u8;
    cb[4] = b'0' + (mm % 10) as u8;
    let ck = core::str::from_utf8(&cb[..5]).unwrap_or("--:--");
    fb_text((FB_W - 5 * 24) / 2, 40, ck, 3, c_text().0, c_text().1, c_text().2);
    let days = t.div_euclid(86400);
    let (yy, mo, dd) = crate::shell::civil_from_days(days);
    let _ = yy;
    let months = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    let mn = months[if mo >= 1 && mo <= 12 { (mo - 1) as usize } else { 0 }];
    let mut db = [0u8; 16];
    db[0] = b'0' + (dd / 10) as u8;
    db[1] = b'0' + (dd % 10) as u8;
    db[2] = b' ';
    db[3..6].copy_from_slice(&mn.as_bytes()[..3]);
    fb_text((FB_W - 6 * 16) / 2, 104, core::str::from_utf8(&db[..6]).unwrap_or("-- ---"), 2, c_dim().0, c_dim().1, c_dim().2);
}

/// Run the ZikD display server. Returns when the user presses q or Esc.
pub fn gui_run() {
    unsafe {
        if !fb_open() {
            crate::shell::put("gui: cannot open /dev/fb0 — koi framebuffer nahi. VirtualBox me GRUB menu se\n"); crate::shell::put("     'VirtualBox / safe graphics 1280x800' entry chuno (nomodeset + 1280x800 fb).\n");
            return;
        }
        // boot splash (logo) — right before the desktop draws, so it is always visible
        splash();
        // /etc/zikrc: "theme dark" -> noor-dark, "fontscale 2" -> integer DPI boost
        {
            let mut zb = [0u8; 1024];
            let n = crate::shell::read_file("/etc/zikrc", &mut zb);
            if n > 0 {
                let t = core::str::from_utf8(&zb[..n as usize]).unwrap_or("");
                if t.contains("theme dark") || t.contains("theme noor-dark") {
                    THEME_DARK = true;
                }
                if t.contains("fontscale 2") {
                    crate::fb::FONT_BOOST = 2;
                }
            }
        }
        KFD = evdev_open();
        MFD = mouse_open();
        TFD = touch_open();
        FOCUS = 0;
        CUR_X = FB_W / 2;
        CUR_Y = FB_H / 2;
        settings_build();
        term_push("ZikriyonOS 32.0.0 — ZikD terminal");
        term_push("type a command (e.g. uname, zikfetch, ls) + Enter");
        // take the console out of text mode so fbcon does not draw over our canvas
        ioctl(0, 0x4B3A, 1);
        draw_all();
        let mut ev = [0u8; 24];
        loop {
            if DRAW_PENDING {
                DRAW_PENDING = false;
                draw_now();
            }
            // poll keyboard, mouse and touchscreen
            let mut pf = [
                PollFd { fd: KFD as i32, events: 1, revents: 0 },
                PollFd { fd: MFD as i32, events: 1, revents: 0 },
                PollFd { fd: TFD as i32, events: 1, revents: 0 },
            ];
            let nfd = if TFD >= 0 { 3 } else if MFD >= 0 { 2 } else { 1 };
            if KFD < 0 && MFD < 0 && TFD < 0 {
                break;
            }
            if KFD < 0 {
                pf[0] = PollFd { fd: MFD as i32, events: 1, revents: 0 };
                pf[1].fd = -1;
            }
            let pr = poll(pf.as_mut_ptr(), nfd, 16); // 60 fps tick
            // console (serial) input: 'q' or Ctrl+C exits the desktop (back to the shell)
            {
                let mut k2 = 0usize;
                while k2 < 2 {
                    let cfd = crate::shell::IN_FDS[k2];
                    if cfd >= 0 {
                        let mut cpf = [PollFd { fd: cfd as i32, events: 1, revents: 0 }];
                        if poll(cpf.as_mut_ptr(), 1, 0) > 0 && cpf[0].revents & 1 != 0 {
                            let mut cb = [0u8; 64];
                            let cn = read(cfd, cb.as_mut_ptr(), 64);
                            if cn > 0 {
                                let mut k = 0usize;
                                while k < cn as usize {
                                    if cb[k] == b'q' || cb[k] == 3 {
                                        return;
                                    }
                                    k += 1;
                                }
                            }
                        }
                    }
                    k2 += 1;
                }
            }
            if pr <= 0 {
                continue;
            }
            // ---- keyboard ----
            if KFD >= 0 && pf[0].revents & 1 != 0 {
                loop {
                    let n = read(KFD, ev.as_mut_ptr(), 24);
                    if n < 24 {
                        break;
                    }
                    let etype = u16::from_le_bytes([ev[16], ev[17]]);
                    let code = u16::from_le_bytes([ev[18], ev[19]]);
                    let value = i32::from_le_bytes([ev[20], ev[21], ev[22], ev[23]]);
                    if etype == 1 && code == 56 && value == 0 {
                        ALT_DOWN = false;
                        continue;
                    }
                    if etype != 1 || value != 1 {
                        continue;
                    }
                    if ZK {
                        match code {
                            1 => { ZK = false; }
                            14 => { if ZK_INLEN > 0 { ZK_INLEN -= 1; } }
                            28 => { zk_run(); }
                            _ => {
                                if let Some(c) = key_char(code) {
                                    if ZK_INLEN < 90 && (c >= 0x20 && c < 0x7f) {
                                        ZK_IN[ZK_INLEN] = c;
                                        ZK_INLEN += 1;
                                    }
                                }
                            }
                        }
                        draw_all();
                        continue;
                    }
                    if code == 65 {
                        // F7: Zinkyte browser
                        ZK = !ZK;
                        ZK_N = 0;
                        draw_all();
                        continue;
                    }
                    if STORE {
                        match code {
                            103 => { STORE_SEL = if STORE_SEL == 0 { 3 } else { STORE_SEL - 1 }; draw_all(); }
                            108 => { STORE_SEL = (STORE_SEL + 1) % 4; draw_all(); }
                            28 => store_choose(),
                            1 => { STORE = false; draw_all(); }
                            _ => {}
                        }
                        continue;
                    }
                    if code == 64 {
                        // F6: Zikriyon Store
                        STORE = !STORE;
                        STORE_SEL = 0;
                        draw_all();
                        continue;
                    }
                    if OV {
                        match code {
                            103 => { OV_SEL = if OV_SEL == 0 { 6 } else { OV_SEL - 1 }; draw_all(); }
                            108 => { OV_SEL = (OV_SEL + 1) % 7; draw_all(); }
                            28 => ov_choose(),
                            1 => { OV = false; draw_all(); }
                            _ => {}
                        }
                        continue;
                    }
                    if code == 56 {
                        ALT_DOWN = true;
                        continue;
                    }
                    if ALT_DOWN && (code == 105 || code == 106) {
                        // Alt+Left / Alt+Right: snap the focused window to half the screen
                        let w = &mut WINS[FOCUS];
                        MAXED[FOCUS] = false;
                        let area_x = 70u32;
                        let area_w = FB_W - area_x - 12;
                        let half = (area_w - 6) / 2;
                        w.y = 46;
                        w.h = FB_H - 46 - 56;
                        w.w = half;
                        w.x = if code == 105 { area_x } else { area_x + half + 6 };
                        draw_all();
                        continue;
                    }
                    if ALT_DOWN && code == 103 {
                        // Alt+Up: maximise
                        toggle_max(FOCUS);
                        raise_window(FOCUS);
                        draw_all();
                        continue;
                    }
                    if code == 15 && ALT_DOWN {
                        // Alt+Tab: task switcher
                        OV = !OV;
                        OV_SEL = FOCUS;
                        draw_all();
                        continue;
                    }
                    if code == 61 {
                        // F3: workspace overview
                        OV = !OV;
                        OV_SEL = FOCUS;
                        draw_all();
                        continue;
                    }
                    if INST {
                        match code {
                            28 => inst_run(),
                            1 => { INST = false; }
                            _ => {}
                        }
                        draw_all();
                        continue;
                    }
                    if code == 66 {
                        // F8: installer wizard
                        INST = !INST;
                        INST_N = 0;
                        draw_all();
                        continue;
                    }
                    if CAL {
                        if code == 1 || code == 28 || code == 88 {
                            CAL = false;
                            draw_all();
                        }
                        continue;
                    }
                    if NOTIF {
                        if code == 1 || code == 28 || code == 88 {
                            NOTIF = false;
                            draw_all();
                        }
                        continue;
                    }
                    if QS {
                        match code {
                            103 => { QS_SEL = if QS_SEL == 0 { 4 } else { QS_SEL - 1 }; draw_all(); }
                            108 => { QS_SEL = (QS_SEL + 1) % 5; draw_all(); }
                            28 => qs_choose(),
                            1 => { QS = false; draw_all(); }
                            _ => {}
                        }
                        continue;
                    }
                    if ABOUT {
                        if code == 1 || code == 88 || code == 28 {
                            ABOUT = false;
                            draw_all();
                        }
                        continue;
                    }
                    if POWER {
                        match code {
                            103 => { POWER_SEL = if POWER_SEL == 0 { 2 } else { POWER_SEL - 1 }; draw_all(); }
                            108 => { POWER_SEL = (POWER_SEL + 1) % 3; draw_all(); }
                            28 => power_choose(),
                            1 => { POWER = false; draw_all(); }
                            _ => {}
                        }
                        continue;
                    }
                    if KEYS {
                        if code == 88 || code == 1 {
                            KEYS = false;
                            draw_all();
                        }
                        continue;
                    }
                    if VIEW {
                        // any of Esc / Enter / q closes the viewer
                        if code == 1 || code == 28 || code == 16 {
                            VIEW = false;
                            draw_all();
                        }
                        continue;
                    }
                    if CTX {
                        match code {
                            103 => CTX_SEL = (CTX_SEL + 2) % 3,
                            108 => CTX_SEL = (CTX_SEL + 1) % 3,
                            28 => ctx_choose(),
                            1 => CTX = false,
                            _ => {}
                        }
                        draw_all();
                        continue;
                    }
                    if LAUNCHER {
                        match code {
                            103 => {
                                let mut k = 0usize;
                                while k < 8 {
                                    let c = if LAUNCH_SEL == 0 { 7 } else { LAUNCH_SEL - 1 };
                                    LAUNCH_SEL = c;
                                    if lq_match(c) {
                                        break;
                                    }
                                    k += 1;
                                }
                            }
                            108 => {
                                let mut k = 0usize;
                                while k < 8 {
                                    LAUNCH_SEL = (LAUNCH_SEL + 1) % 8;
                                    if lq_match(LAUNCH_SEL) {
                                        break;
                                    }
                                    k += 1;
                                }
                            }
                            28 => launch_choose(),
                            1 => {
                                if LQLEN > 0 {
                                    LQLEN = 0;
                                } else {
                                    LAUNCHER = false;
                                }
                            }
                            14 => {
                                if LQLEN > 0 {
                                    LQLEN -= 1;
                                }
                            }
                            _ => {
                                if let Some(c) = key_char(code) {
                                    if LQLEN < 20 && (c.is_ascii_alphanumeric() || c == b' ' || c == b'-') {
                                        LQ[LQLEN] = c;
                                        LQLEN += 1;
                                        // select the first match
                                        let mut k = 0usize;
                                        while k < 8 {
                                            if lq_match(k) {
                                                LAUNCH_SEL = k;
                                                break;
                                            }
                                            k += 1;
                                        }
                                    }
                                }
                            }
                        }
                        draw_all();
                        continue;
                    }
                    if code == 59 {
                        // F1: toggle the launcher
                        LAUNCHER = true;
                        LAUNCH_SEL = 0;
                        draw_all();
                        continue;
                    }
                    if code == 88 {
                        // F12: shortcut keys overlay
                        KEYS = !KEYS;
                        draw_all();
                        continue;
                    }
                    if code == 63 {
                        // F5: toggle maximise for the focused window
                        toggle_max(FOCUS);
                        raise_window(FOCUS);
                        draw_all();
                        continue;
                    }
                    if code == 62 {
                        // F4: close the focused window (focus moves to the next visible one)
                        CLOSED[FOCUS] = true;
                        MINI[FOCUS] = false;
                        let mut nf = FOCUS;
                        let mut k = 0;
                        loop {
                            nf = (nf + 1) % 7;
                            k += 1;
                            if !CLOSED[nf] || k > 6 {
                                break;
                            }
                        }
                        FOCUS = nf;
                        draw_all();
                        continue;
                    }
                    let focused_term = WINS[FOCUS].title == "zik-sh — terminal";
                    let focused_files = WINS[FOCUS].title.starts_with("files");
                    let focused_settings = WINS[FOCUS].title == "settings";
                    let focused_notes = WINS[FOCUS].title == "notes";
                    let focused_calc = WINS[FOCUS].title == "calc";
                    // editor window: type text, Backspace, Enter = newline, F2 = save
                    if focused_notes {
                        if code == 60 {
                            notes_save();
                            draw_all();
                            continue;
                        }
                        if code == 14 {
                            if NOTE_LEN > 0 {
                                NOTE_LEN -= 1;
                                NOTE_SAVED = false;
                            }
                            draw_all();
                            continue;
                        }
                        if code == 28 {
                            if NOTE_LEN < 599 {
                                NOTE[NOTE_LEN] = b'\n';
                                NOTE_LEN += 1;
                                NOTE_SAVED = false;
                            }
                            draw_all();
                            continue;
                        }
                        if let Some(c) = key_char(code) {
                            if NOTE_LEN < 599 {
                                NOTE[NOTE_LEN] = c;
                                NOTE_LEN += 1;
                                NOTE_SAVED = false;
                            }
                            draw_all();
                            continue;
                        }
                    }
                    // calculator window: digits and operators, Enter = evaluate, Esc = clear
                    if focused_calc {
                        if code == 28 {
                            calc_run();
                            draw_all();
                            continue;
                        }
                        if code == 1 {
                            CALC_LEN = 0;
                            CALC_RLEN = 0;
                            draw_all();
                            continue;
                        }
                        if code == 14 {
                            if CALC_LEN > 0 {
                                CALC_LEN -= 1;
                            }
                            draw_all();
                            continue;
                        }
                        let cc: Option<u8> = match code {
                            13 => Some(b'+'),
                            12 => Some(b'-'),
                            55 => Some(b'*'),
                            53 => Some(b'/'),
                            _ => key_char(code).filter(|c| (*c >= b'0' && *c <= b'9') || *c == b' '),
                        };
                        if let Some(c) = cc {
                            if CALC_LEN < 46 {
                                CALC_IN[CALC_LEN] = c;
                                CALC_LEN += 1;
                            }
                            draw_all();
                            continue;
                        }
                    }
                    if focused_settings {
                        match code {
                            103 => {
                                SET_SEL = (SET_SEL + 2) % 3;
                                draw_all();
                                continue;
                            }
                            108 => {
                                SET_SEL = (SET_SEL + 1) % 3;
                                draw_all();
                                continue;
                            }
                            28 => {
                                settings_toggle();
                                draw_all();
                                continue;
                            }
                            _ => {}
                        }
                    }
                    // files window: arrows move the selection, Enter opens a directory
                    if focused_files && !MINI[FOCUS] {
                        match code {
                            103 => {
                                if FILE_SEL > 0 {
                                    FILE_SEL -= 1;
                                }
                                draw_all();
                                continue;
                            }
                            108 => {
                                if FILE_SEL + 1 < FILE_N {
                                    FILE_SEL += 1;
                                }
                                draw_all();
                                continue;
                            }
                            28 => {
                                files_enter();
                                draw_all();
                                continue;
                            }
                            35 => {
                                // h: home directory
                                files_load("/root");
                                draw_all();
                                continue;
                            }
                            19 => {
                                // r: root directory
                                files_load("/");
                                draw_all();
                                continue;
                            }
                            _ => {}
                        }
                    }
                    match code {
                        1 | 16 => {
                            // Esc or Q: quit (only when the terminal window is not focused)
                            if !focused_term {
                                ioctl(0, 0x4B3A, 0);
                                return;
                            }
                        }
                        15 => {
                            // next visible window
                            let mut nf = FOCUS;
                            let mut k = 0;
                            loop {
                                nf = (nf + 1) % 7;
                                k += 1;
                                if !CLOSED[nf] || k > 6 {
                                    break;
                                }
                            }
                            raise_window(nf);
                        }
                        103 => {
                            if WINS[FOCUS].y >= 20 {
                                WINS[FOCUS].y -= 20;
                            }
                        }
                        108 => {
                            if WINS[FOCUS].y + WINS[FOCUS].h + 20 < FB_H {
                                WINS[FOCUS].y += 20;
                            }
                        }
                        105 => {
                            if WINS[FOCUS].x >= 80 {
                                WINS[FOCUS].x -= 20;
                            }
                        }
                        106 => {
                            if WINS[FOCUS].x + WINS[FOCUS].w + 20 < FB_W {
                                WINS[FOCUS].x += 20;
                            }
                        }
                        28 => {
                            if focused_term {
                                term_run();
                            }
                        }
                        14 => {
                            if focused_term && TERM_INLEN > 0 {
                                TERM_INLEN -= 1;
                            }
                        }
                        _ => {
                            if focused_term {
                                if let Some(c) = key_char(code) {
                                    if TERM_INLEN < 76 {
                                        TERM_IN[TERM_INLEN] = c;
                                        TERM_INLEN += 1;
                                    }
                                }
                            }
                        }
                    }
                    draw_all();
                }
            }
            // ---- mouse ----
            let m_ready = MFD >= 0 && ((nfd >= 2 && pf[1].revents & 1 != 0) || (KFD < 0 && pf[0].revents & 1 != 0));
            let t_ready = TFD >= 0 && ((nfd == 3 && pf[2].revents & 1 != 0) || (KFD < 0 && MFD < 0 && pf[0].revents & 1 != 0));
            if m_ready || t_ready {
                loop {
                    let src = if m_ready { MFD } else { TFD };
                    let n = read(src, ev.as_mut_ptr(), 24);
                    if n < 24 {
                        break;
                    }
                    let mut etype = u16::from_le_bytes([ev[16], ev[17]]);
                    let mut code = u16::from_le_bytes([ev[18], ev[19]]);
                    let mut value = i32::from_le_bytes([ev[20], ev[21], ev[22], ev[23]]);
                    // touchscreen: absolute X/Y -> screen coords; BTN_TOUCH -> BTN_LEFT
                    if t_ready && etype == 3 {
                        if code == 0 {
                            let x = (value - T_MINX) as i64 * (FB_W as i64 - 1) / (T_MAXX - T_MINX) as i64;
                            CUR_X = if x < 0 { 0 } else if x as u32 >= FB_W { FB_W - 1 } else { x as u32 };
                        } else if code == 1 {
                            let y = (value - T_MINY) as i64 * (FB_H as i64 - 1) / (T_MAXY - T_MINY) as i64;
                            CUR_Y = if y < 0 { 0 } else if y as u32 >= FB_H { FB_H - 1 } else { y as u32 };
                        }
                        draw_all();
                        continue;
                    }
                    if t_ready && etype == 1 && code == 330 {
                        // BTN_TOUCH: treat as a left click
                        code = 272;
                    } else if t_ready && etype == 1 && code != 272 {
                        continue;
                    }
                    if etype == 2 {
                        // EV_REL: 0 = X, 1 = Y
                        // VirtualBox ka PS/2 mouse bade deltas bhejta hai -> pointer bahut
                        // tez bhagta hai. Half speed (sirf value/2) + per-event clamp.
                        // 3/4 speed + subpixel accumulator (fractions in 1/4 px): dheere move
                        // ka chhota delta bhi lost nahi hota -> cursor smooth, no stalls.
                        let raw = value * 3;
                        let dv = if code == 0 {
                            FRAC_X += raw;
                            let d = FRAC_X / 4;
                            FRAC_X -= d * 4;
                            d
                        } else if code == 1 {
                            FRAC_Y += raw;
                            let d = FRAC_Y / 4;
                            FRAC_Y -= d * 4;
                            d
                        } else {
                            0
                        };
                        let dv = if dv > 40 { 40 } else if dv < -40 { -40 } else { dv };
                        if code == 0 {
                            let nx = CUR_X as i32 + dv;
                            CUR_X = if nx < 0 { 0 } else if nx as u32 >= FB_W { FB_W - 1 } else { nx as u32 };
                        } else if code == 1 {
                            let ny = CUR_Y as i32 + dv;
                            CUR_Y = if ny < 0 { 0 } else if ny as u32 >= FB_H { FB_H - 1 } else { ny as u32 };
                        }
                        if DRAG >= 0 {
                            let nx = CUR_X as i32 - DRAG_DX;
                            let ny = CUR_Y as i32 - DRAG_DY;
                            let w = &mut WINS[DRAG as usize];
                            w.x = if nx < 62 { 62 } else if nx + w.w as i32 > FB_W as i32 { FB_W - w.w } else { nx as u32 };
                            w.y = if ny < 0 { 0 } else if ny + w.h as i32 > FB_H as i32 { FB_H - w.h } else { ny as u32 };
                        }
                        if RESIZE >= 0 {
                            let w = &mut WINS[RESIZE as usize];
                            let nw = CUR_X as i32 - w.x as i32 - RESIZE_DX;
                            let nh = CUR_Y as i32 - w.y as i32 - RESIZE_DY;
                            w.w = if nw < 200 { 200 } else if w.x + nw as u32 > FB_W { FB_W - w.x } else { nw as u32 };
                            w.h = if nh < 120 { 120 } else if w.y + nh as u32 > FB_H { FB_H - w.y } else { nh as u32 };
                        }
                        draw_all();
                    } else if etype == 1 && code == 273 {
                        // right click: desktop context menu
                        if value == 1 && CUR_X >= 62 {
                            CTX = true;
                            CTX_X = if CUR_X + 180 > FB_W { FB_W - 180 } else { CUR_X };
                            CTX_Y = if CUR_Y + 110 > FB_H { FB_H - 110 } else { CUR_Y };
                            CTX_SEL = 0;
                            draw_all();
                        }
                    } else if etype == 1 && code == 272 {
                        if value == 1 && CTX {
                            // click inside the context menu chooses the item
                            if CUR_X >= CTX_X && CUR_X < CTX_X + 170 && CUR_Y >= CTX_Y + 12 && CUR_Y < CTX_Y + 12 + 84 {
                                let sel = ((CUR_Y - CTX_Y - 12) / 28) as usize;
                                if sel < 3 {
                                    CTX_SEL = sel;
                                    ctx_choose();
                                }
                            } else {
                                CTX = false;
                            }
                            draw_all();
                            continue;
                        }
                        if value == 1 && CUR_X < 62 && CUR_Y < 64 {
                            // the Z emblem: toggle the launcher
                            LAUNCHER = !LAUNCHER;
                            LAUNCH_SEL = 0;
                            draw_all();
                            continue;
                        }
                        if value == 1 && CUR_Y >= FB_H.saturating_sub(44) {
                            // bottom dock (centered: start button + pinned apps)
                            let gx = (FB_W - 224) / 2;
                            if CUR_X >= gx && CUR_X < gx + 40 {
                                LAUNCHER = !LAUNCHER;
                                LAUNCH_SEL = 0;
                            } else if CUR_X >= gx + 44 && CUR_X < gx + 44 + 4 * 46 {
                                let slot = ((CUR_X - gx - 44) / 46) as usize;
                                if slot == 0 { CLOSED[0] = false; MINI[0] = false; FOCUS = 0; raise_window(0); }
                                else if slot == 1 { CLOSED[3] = false; MINI[3] = false; FOCUS = 3; raise_window(3); }
                                else if slot == 2 { CLOSED[4] = false; MINI[4] = false; FOCUS = 4; raise_window(4); }
                                else if slot == 3 { STORE = !STORE; STORE_SEL = 0; }
                            }
                            draw_all();
                            continue;
                        }
                        if value == 1 && ZK {
                            let pw = 760u32;
                            let px = (FB_W - pw) / 2;
                            let py = 90u32;
                            if !(CUR_X >= px && CUR_X < px + pw && CUR_Y >= py && CUR_Y < py + 460) {
                                ZK = false;
                                draw_all();
                            }
                            continue;
                        }
                        if value == 1 && STORE {
                            let pw = 420u32;
                            let px = (FB_W - pw) / 2;
                            let py = 140u32;
                            if CUR_X >= px && CUR_X < px + pw && CUR_Y >= py + 66 && CUR_Y < py + 66 + 4 * 36 {
                                STORE_SEL = ((CUR_Y - py - 66) / 36) as usize;
                                store_choose();
                                continue;
                            }
                            STORE = false;
                            draw_all();
                            continue;
                        }
                        if value == 1 && OV {
                            let pw = 420u32;
                            let px = (FB_W - pw) / 2;
                            let py = 120u32;
                            if CUR_X >= px && CUR_X < px + pw && CUR_Y >= py + 40 && CUR_Y < py + 40 + 7 * 34 {
                                OV_SEL = ((CUR_Y - py - 40) / 34) as usize;
                                ov_choose();
                                continue;
                            }
                            OV = false;
                            draw_all();
                            continue;
                        }
                        if value == 1 && !CLOSED[3] && CUR_X >= WINS[3].x && CUR_X < WINS[3].x + 64 && CUR_Y >= WINS[3].y + 38 && CUR_Y < WINS[3].y + 38 + 4 * 18 {
                            // files sidebar: Home / Root / /etc / /tmp
                            let paths = ["/root", "/", "/etc", "/tmp"];
                            let k = ((CUR_Y - WINS[3].y - 38) / 18) as usize;
                            files_load(paths[k]);
                            FOCUS = 3;
                            raise_window(3);
                            draw_all();
                            continue;
                        }
                        if value == 1 && INST {
                            INST = false;
                            draw_all();
                            continue;
                        }
                        if value == 1 && CAL {
                            CAL = false;
                            draw_all();
                            continue;
                        }
                        if value == 1 && CUR_Y >= FB_H.saturating_sub(44) && CUR_X >= FB_W.saturating_sub(80) {
                            CAL = !CAL;
                            draw_all();
                            continue;
                        }
                        if value == 1 && NOTIF {
                            NOTIF = false;
                            draw_all();
                            continue;
                        }
                        if value == 1 && CUR_X >= FB_W.saturating_sub(110) && CUR_X < FB_W.saturating_sub(66) && CUR_Y >= 10 && CUR_Y < 38 {
                            NOTIF = !NOTIF;
                            QS = false;
                            draw_all();
                            continue;
                        }
                        if value == 1 && QS {
                            let pw = 320u32;
                            let px = FB_W.saturating_sub(pw + 16);
                            let py = 46u32;
                            if CUR_X >= px && CUR_X < px + pw && CUR_Y >= py + 36 && CUR_Y < py + 36 + 5 * 34 {
                                QS_SEL = ((CUR_Y - py - 36) / 34) as usize;
                                qs_choose();
                                continue;
                            }
                            QS = false;
                            draw_all();
                            continue;
                        }
                        if value == 1 && CUR_X >= FB_W.saturating_sub(56) && CUR_X < FB_W.saturating_sub(12) && CUR_Y >= 10 && CUR_Y < 38 {
                            QS = !QS;
                            QS_SEL = 0;
                            draw_all();
                            continue;
                        }
                        if value == 1 && ABOUT {
                            ABOUT = false;
                            draw_all();
                            continue;
                        }
                        if value == 1 {
                            let cw = 236u32;
                            let cx = FB_W.saturating_sub(cw + 24);
                            if CUR_X >= cx && CUR_X < cx + cw && CUR_Y >= 124 && CUR_Y < 124 + 104 {
                                ABOUT = true;
                                draw_all();
                                continue;
                            }
                        }
                        if value == 1 && POWER {
                            let pw = 300u32;
                            let px = (FB_W - pw) / 2;
                            let py = 120u32;
                            if CUR_X >= px && CUR_X < px + pw && CUR_Y >= py + 70 && CUR_Y < py + 70 + 3 * 36 {
                                POWER_SEL = ((CUR_Y - py - 70) / 36) as usize;
                                power_choose();
                                continue;
                            }
                            POWER = false;
                            draw_all();
                            continue;
                        }
                        if value == 1 && CUR_X >= (FB_W - 150) / 2 && CUR_X < (FB_W + 150) / 2 && CUR_Y >= 10 && CUR_Y < 40 {
                            // the top clock pill: open the power menu
                            POWER = true;
                            POWER_SEL = 0;
                            draw_all();
                            continue;
                        }
                        if value == 1 && LAUNCHER && CUR_X >= 84 && CUR_X < 84 + 2 * 182 && CUR_Y >= 146 && CUR_Y < 146 + 4 * 64 {
                            let col = ((CUR_X - 84) / 182) as usize;
                            let row = ((CUR_Y - 146) / 64) as usize;
                            let sel = lq_nth(row * 2 + col);
                            if sel >= 0 {
                                LAUNCH_SEL = sel as usize;
                                launch_choose();
                            }
                            draw_all();
                            continue;
                        }
                        if value == 1 && CUR_X >= 76 && CUR_X < 136 && CUR_Y >= 92 && CUR_Y < 92 + 3 * 92 {
                            let k = ((CUR_Y - 92) / 92) as usize;
                            if k == 0 { CLOSED[3] = false; MINI[3] = false; FOCUS = 3; raise_window(3); }
                            else if k == 1 { ZK = !ZK; ZK_N = 0; }
                            else if k == 2 { CLOSED[4] = false; MINI[4] = false; FOCUS = 4; raise_window(4); }
                            draw_all();
                            continue;
                        }
                        if value == 1 {
                            // press: focus the window under the cursor; start drag on its title bar
                            let mut hit: i32 = -1;
                            let mut i = 0usize;
                            while i < 7 {
                                if !CLOSED[i] {
                                    let w = &WINS[i];
                                    let hh = if MINI[i] { 30 } else { w.h };
                                    if CUR_X >= w.x && CUR_X < w.x + w.w && CUR_Y >= w.y && CUR_Y < w.y + hh {
                                        hit = i as i32;
                                    }
                                }
                                i += 1;
                            }
                            if hit >= 0 {
                                let hi = hit as usize;
                                let w = &WINS[hi];
                                // window buttons: close (x), minimise (—), maximise (□)
                                let bx = w.x + w.w - 16 - 22;
                                let mx = bx - 20;
                                let zx = mx - 20;
                                if CUR_Y >= w.y + 8 && CUR_Y < w.y + 22 {
                                    if CUR_X >= zx && CUR_X < zx + 14 {
                                        toggle_max(hi);
                                        raise_window(hi);
                                        draw_all();
                                        continue;
                                    }
                                    if CUR_X >= bx && CUR_X < bx + 14 {
                                        CLOSED[hi] = true;
                                        MINI[hi] = false;
                                        let mut nf = hi;
                                        let mut k = 0;
                                        loop {
                                            nf = (nf + 1) % 7;
                                            k += 1;
                                            if !CLOSED[nf] || k > 6 {
                                                break;
                                            }
                                        }
                                        FOCUS = nf;
                                        draw_all();
                                        continue;
                                    }
                                    if CUR_X >= mx && CUR_X < mx + 14 {
                                        MINI[hi] = !MINI[hi];
                                        if MINI[hi] {
                                            HSAVE[hi] = w.h;
                                            WINS[hi].h = 30;
                                        } else {
                                            WINS[hi].h = if HSAVE[hi] == 0 { w.h } else { HSAVE[hi] };
                                        }
                                        draw_all();
                                        continue;
                                    }
                                }
                                // bottom-right corner: resize handle (16x16)
                                if !MINI[hi] && CUR_X + 16 >= w.x + w.w && CUR_X <= w.x + w.w + 2
                                    && CUR_Y + 16 >= w.y + w.h && CUR_Y <= w.y + w.h + 2
                                {
                                    raise_window(hi);
                                    RESIZE = hit;
                                    RESIZE_DX = CUR_X as i32 - (w.x + w.w) as i32;
                                    RESIZE_DY = CUR_Y as i32 - (w.y + w.h) as i32;
                                    draw_all();
                                    continue;
                                }
                                raise_window(hi);
                                if CUR_Y >= w.y && CUR_Y < w.y + 30 && !MINI[hi] {
                                    // double-click on the title bar = maximise / restore (Windows)
                                    let now = mono_ms();
                                    if LAST_CLICK_WIN == hi && now.saturating_sub(LAST_CLICK_MS) < 400 {
                                        toggle_max(hi);
                                        LAST_CLICK_WIN = 99;
                                    } else {
                                        LAST_CLICK_MS = now;
                                        LAST_CLICK_WIN = hi;
                                        DRAG = hit;
                                        DRAG_DX = CUR_X as i32 - w.x as i32;
                                        DRAG_DY = CUR_Y as i32 - w.y as i32;
                                    }
                                }
                            }
                            draw_all();
                        } else if value == 0 {
                            // snap-to-edge (Windows 11): drop a dragged window at the top ->
                            // maximise, at the left/right edge -> snap to half the screen
                            if DRAG >= 0 {
                                let wi = DRAG as usize;
                                if CUR_Y <= 6 {
                                    toggle_max(wi);
                                } else if CUR_X <= 6 || CUR_X >= FB_W.saturating_sub(6) {
                                    MAXED[wi] = false;
                                    let area_x = 70u32;
                                    let area_w = FB_W - area_x - 12;
                                    let half = (area_w - 6) / 2;
                                    let w = &mut WINS[wi];
                                    w.y = 46;
                                    w.h = FB_H - 46 - 56;
                                    w.w = half;
                                    w.x = if CUR_X <= 6 { area_x } else { area_x + half + 6 };
                                }
                                FOCUS = wi;
                                raise_window(wi);
                                draw_all();
                            }
                            DRAG = -1;
                            RESIZE = -1;
                        }
                    }
                }
            }
            if quit_requested() {
                break;
            }
        }
        ioctl(0, 0x4B3A, 0);
    }
}

static mut QUIT: bool = false;

fn quit_requested() -> bool {
    unsafe { QUIT }
}


// ---------- v6.0.4: boot splash (logo, Windows-style) ----------

/// Boot splash: dark gradient + the ZikriyonOS logo for ~1.6 s. Skipped when there is
/// no framebuffer (console entries).
pub fn splash() {
    unsafe {
        if !fb_open() {
            crate::shell::put("splash: /dev/fb0 not ready — splash skipped\n");
            return;
        }
        ioctl(0, 0x4B3A, 1); // KD_GRAPHICS: no console text over the splash
        // background
        let mut y = 0u32;
        while y < FB_H {
            let t = (y * 255 / (FB_H - 1)) as u32;
            let r = (BG_TOP.0 as u32 * (255 - t) + BG_BOT.0 as u32 * t) / 255;
            let g = (BG_TOP.1 as u32 * (255 - t) + BG_BOT.1 as u32 * t) / 255;
            let b = (BG_TOP.2 as u32 * (255 - t) + BG_BOT.2 as u32 * t) / 255;
            fb_rect(0, y, FB_W, 1, r as u8, g as u8, b as u8);
            y += 1;
        }
        // logo (80x80 ppm, scale 3 -> 240x240)
        let lw = 240u32;
        let lx = (FB_W - lw) / 2;
        let ly = (FB_H - lw) / 2 - 40;
        fb_ppm(lx, ly, 3, "/usr/share/zikos/logo.ppm");
        fb_text(lx + 40, ly + lw + 24, "ZikriyonOS", 3, c_text().0, c_text().1, c_text().2);
        fb_text(lx + 46, ly + lw + 70, "ZikOS kernel 7.3.11", 1, c_dim().0, c_dim().1, c_dim().2);
        // progress bar
        let bw = 320u32;
        let bx = (FB_W - bw) / 2;
        let by = FB_H - 90;
        fb_rect(bx, by, bw, 4, 30, 28, 58);
        let t0 = mono_ms();
        let mut p = 0u32;
        while p < bw {
            let elapsed = mono_ms() - t0;
            let want = (elapsed as u32 * bw / 1400) as u32;
            while p < want.min(bw) {
                fb_rect(bx + p, by, 1, 4, c_amber().0, c_amber().1, c_amber().2);
                p += 1;
            }
        }
        ioctl(0, 0x4B3A, 0); // back to text mode for the console
    }
}
