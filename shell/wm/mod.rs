//! ZikD — ZikriyonOS ka apna display server + window manager ("Noor" design language).
//!
//! Sab kuch apna: framebuffer (/dev/fb0), zik-inputd mediated input, compositor,
//! window frames, panel. Koi X11, Wayland, KDE, GTK nahi.
//!
//! Design "Paper Glass": bright layered wallpaper, frosted panels, and crisp native
//! framebuffer window chrome. Noor Dark remains available from /etc/zikrc.

use crate::fb::*;
use crate::shell::PathBuf;
use crate::sys::*;

static ZDS_PROBE_ARGV: [&[u8]; 1] = [b"zds-probe\0"];
static ZDS_PROBE_ENVP: [&[u8]; 0] = [];
static ZIK_INPUTD_ARGV: [&[u8]; 1] = [b"zik-inputd\0"];
static ZIK_INPUTD_ENVP: [&[u8]; 0] = [];
static ZIK_FILES_ARGV: [&[u8]; 1] = [b"zik-files\0"];
static ZIK_SETTINGS_ARGV: [&[u8]; 1] = [b"zik-settings\0"];
static ZIK_APP_ENVP: [&[u8]; 0] = [];
static mut INPUTD_RESTART_AFTER_MS: u64 = 0;

type Rgb = (u8, u8, u8);

#[derive(Clone, Copy)]
struct Wallpaper {
    top: Rgb,
    middle: Rgb,
    bottom: Rgb,
}

#[derive(Clone, Copy)]
struct Theme {
    text: Rgb,
    muted: Rgb,
    accent: Rgb,
    selection: Rgb,
    window: Rgb,
    border: Rgb,
    highlight: Rgb,
    panel: Rgb,
    panel_shadow: Rgb,
    panel_item: Rgb,
    panel_selected: Rgb,
    input: Rgb,
    login_input: Rgb,
    sidebar: Rgb,
    divider: Rgb,
    file_selected: Rgb,
    folder: Rgb,
    folder_tab: Rgb,
    folder_highlight: Rgb,
    dock: Rgb,
    dock_border: Rgb,
    chip: Rgb,
    launcher_tile: Rgb,
    launcher_tile_selected: Rgb,
    cursor_shadow: Rgb,
    cursor_outline: Rgb,
    cursor_fill: Rgb,
    icon_glyph: Rgb,
    gear_body: Rgb,
    gear_inner: Rgb,
    gear_hole: Rgb,
    close_bg: Rgb,
    close_glyph: Rgb,
    progress_track: Rgb,
    ribbon_tints: [Rgb; 3],
    icon_rim: Rgb,
    icon_shadow: Rgb,
    title_top: Rgb,
    title_bottom: Rgb,
    shadow: [Rgb; 4],
    icon_colors: [Rgb; 4],
    wallpapers: [Wallpaper; 3],
    title_height: u32,
    dock_height: u32,
    icon_size: u32,
    shadow_pad: u32,
}

const PAPER_GLASS: Theme = Theme {
    text: (15, 23, 42),
    muted: (71, 85, 105),
    accent: (29, 78, 216),
    selection: (226, 237, 250),
    window: (255, 255, 255),
    border: (203, 213, 225),
    highlight: (255, 255, 255),
    panel: (255, 255, 255),
    panel_shadow: (196, 210, 226),
    panel_item: (248, 250, 252),
    panel_selected: (226, 237, 250),
    input: (248, 250, 252),
    login_input: (248, 250, 252),
    sidebar: (248, 250, 252),
    divider: (226, 232, 240),
    file_selected: (232, 241, 249),
    folder: (117, 173, 216),
    folder_tab: (103, 158, 203),
    folder_highlight: (143, 192, 226),
    dock: (246, 249, 253),
    dock_border: (203, 213, 225),
    chip: (15, 23, 42),
    launcher_tile: (248, 250, 252),
    launcher_tile_selected: (226, 237, 250),
    cursor_shadow: (203, 213, 225),
    cursor_outline: (15, 23, 42),
    cursor_fill: (255, 255, 255),
    icon_glyph: (255, 255, 255),
    gear_body: (74, 91, 119),
    gear_inner: (203, 213, 225),
    gear_hole: (74, 91, 119),
    close_bg: (254, 235, 235),
    close_glyph: (153, 27, 27),
    progress_track: (226, 232, 240),
    ribbon_tints: [(255, 255, 255), (199, 220, 242), (255, 255, 255)],
    icon_rim: (148, 163, 184),
    icon_shadow: (203, 213, 225),
    title_top: (249, 252, 255),
    title_bottom: (228, 239, 250),
    shadow: [(236, 241, 247), (224, 232, 241), (211, 222, 235), (196, 210, 226)],
    icon_colors: [(111, 177, 224), (194, 210, 174), (53, 69, 84), (166, 175, 198)],
    wallpapers: [
        Wallpaper { top: (218, 237, 255), middle: (235, 245, 253), bottom: (250, 249, 245) },
        Wallpaper { top: (224, 239, 255), middle: (239, 246, 252), bottom: (249, 248, 243) },
        Wallpaper { top: (216, 234, 250), middle: (232, 244, 251), bottom: (248, 249, 246) },
    ],
    title_height: 32,
    dock_height: 46,
    icon_size: 68,
    shadow_pad: 8,
};

const NOOR_DARK: Theme = Theme {
    text: (232, 232, 244),
    muted: (130, 132, 160),
    accent: (139, 108, 255),
    selection: (56, 44, 96),
    window: (20, 18, 44),
    border: (72, 64, 112),
    highlight: (100, 92, 132),
    panel: (24, 22, 48),
    panel_shadow: (8, 6, 22),
    panel_item: (34, 30, 64),
    panel_selected: (56, 44, 96),
    input: (14, 12, 34),
    login_input: (30, 28, 58),
    sidebar: (26, 22, 58),
    divider: (60, 56, 110),
    file_selected: (40, 34, 78),
    folder: (117, 173, 216),
    folder_tab: (103, 158, 203),
    folder_highlight: (143, 192, 226),
    dock: (24, 22, 48),
    dock_border: (72, 64, 112),
    chip: (34, 30, 64),
    launcher_tile: (34, 30, 64),
    launcher_tile_selected: (56, 44, 96),
    cursor_shadow: (12, 10, 28),
    cursor_outline: (232, 232, 244),
    cursor_fill: (20, 18, 44),
    icon_glyph: (255, 255, 255),
    gear_body: (74, 91, 119),
    gear_inner: (203, 213, 225),
    gear_hole: (74, 91, 119),
    close_bg: (74, 30, 48),
    close_glyph: (255, 150, 170),
    progress_track: (30, 28, 58),
    ribbon_tints: [(255, 255, 255), (199, 220, 242), (255, 255, 255)],
    icon_rim: (100, 92, 132),
    icon_shadow: (12, 10, 28),
    title_top: (42, 34, 84),
    title_bottom: (28, 24, 60),
    shadow: [(30, 27, 54), (24, 21, 47), (18, 15, 39), (12, 10, 30)],
    icon_colors: [(49, 73, 126), (83, 61, 123), (53, 52, 75), (70, 67, 100)],
    wallpapers: [
        Wallpaper { top: (22, 16, 56), middle: (14, 11, 39), bottom: (8, 6, 22) },
        Wallpaper { top: (6, 26, 46), middle: (4, 18, 33), bottom: (3, 10, 18) },
        Wallpaper { top: (44, 18, 48), middle: (24, 13, 33), bottom: (12, 8, 16) },
    ],
    title_height: 32,
    dock_height: 46,
    icon_size: 60,
    shadow_pad: 8,
};

fn theme() -> Theme {
    unsafe { if THEME_DARK { NOOR_DARK } else { PAPER_GLASS } }
}

struct Win {
    x: u32,
    y: u32,
    w: u32,
    h: u32,
    title: &'static str,
    body: &'static str,
}

static mut WINS: [Win; 7] = [
    Win { x: 354, y: 150, w: 590, h: 350, title: "zik-sh — terminal", body: "" },
    Win { x: 620, y: 210, w: 400, h: 200, title: "zos", body: "hello    1.0  installed\nsysinfo  1.0  installed\nmotd     1.0  -\nzikcalc  1.0  -" },
    Win { x: 400, y: 470, w: 380, h: 260, title: "system", body: "kernel  7.3.11-ZIKOS\nshell   zik-sh\nserver  ZikD\nwm      ZikWM (Noor)" },
    Win { x: 650, y: 330, w: 470, h: 286, title: "files — /home", body: "" },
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
const WP_NAMES: [&str; 3] = ["Paper", "Cloud", "Frost"];
const TZ_LIST: [&str; 5] = ["+05:30", "+00:00", "+03:00", "+09:00", "-05:00"];
static mut FOCUS: usize = 0;
static mut KFD: isize = -1;
static mut MFD: isize = -1;
static mut TFD: isize = -1;
static mut LAST_INPUT_RESCAN_MS: u64 = 0;
static mut T_MINX: i32 = 0;
static mut T_MAXX: i32 = 1;
static mut T_MINY: i32 = 0;
static mut T_MAXY: i32 = 1;
static mut CUR_X: u32 = 640;
static mut CUR_Y: u32 = 400;
static mut ORDER: [usize; 7] = [1, 2, 4, 5, 6, 0, 3];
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
static mut CLOSED: [bool; 7] = [false, true, true, false, true, true, true];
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

// Theme selection is read from /etc/zikrc before the compositor starts.
static mut THEME_DARK: bool = false;

fn c_amber() -> Rgb { theme().accent }
fn c_indigo() -> Rgb { theme().accent }
fn c_text() -> Rgb { theme().text }
fn c_dim() -> Rgb { theme().muted }

static mut DRAW_PENDING: bool = false;
static mut APP_COMPOSITOR_DIAG_EMITTED: bool = false;
static mut APP_SCENE_PIXEL_DIAG_EMITTED: bool = false;
static mut APP_BLIT_PIXEL_DIAG_EMITTED: bool = false;
static mut F1_INPUT_DIAG_EMITTED: bool = false;
static mut KEYBOARD_FIFO_DIAG_EMITTED: bool = false;
static mut LAST_DRAWN_CURSOR_X: u32 = 0;
static mut LAST_DRAWN_CURSOR_Y: u32 = 0;
static mut CURSOR_DRAWN: bool = false;
static mut CURSOR_DIRTY: bool = true;
static mut LAST_DOCK_TICK_MS: u64 = 0;
static mut LAST_DRAWN_WP: usize = 99;
static mut LAST_DRAWN_DARK: bool = false;
static mut LAST_OVERLAY_ACTIVE: bool = false;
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
const LAUNCH_ITEMS: [&str; 6] = ["Terminal", "Zikriyon Files", "Zinkyte", "Settings", "Zikriyon Store", "Text Editor"];

/// Read a directory and keep the first 8 names for the files window.
unsafe fn files_load(dir: &str) {
    let n = if dir.len() > 63 { 63 } else { dir.len() };
    FILE_PATH[..n].copy_from_slice(&dir.as_bytes()[..n]);
    FILE_PATH_LEN = n;
    FILE_SEL = 0;
    FILE_N = 0;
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
    let t = theme();
    let px = (FB_W / 2).saturating_sub(260);
    let py = 120u32;
    let pw = 520u32;
    let ph = 14 * 14 + 60;
    fb_rect(px + 5, py + 6, pw, ph, t.panel_shadow.0, t.panel_shadow.1, t.panel_shadow.2);
    fb_rect(px, py, pw, ph, t.panel.0, t.panel.1, t.panel.2);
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
    let t = theme();
    let pw = 420u32;
    let ph = 4 * 36 + 70;
    let px = (FB_W - pw) / 2;
    let py = 140u32;
    fb_rect(px + 6, py + 8, pw, ph, t.panel_shadow.0, t.panel_shadow.1, t.panel_shadow.2);
    fb_rect(px, py, pw, ph, t.panel.0, t.panel.1, t.panel.2);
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
        let row = if sel { t.panel_selected } else { t.panel_item };
        fb_rect(px + 10, iy, pw - 20, 32, row.0, row.1, row.2);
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
    let t = theme();
    let pw = 420u32;
    let ph = 7 * 34 + 64;
    let px = (FB_W - pw) / 2;
    let py = 120u32;
    fb_rect(px + 6, py + 8, pw, ph, t.panel_shadow.0, t.panel_shadow.1, t.panel_shadow.2);
    fb_rect(px, py, pw, ph, t.panel.0, t.panel.1, t.panel.2);
    fb_rect(px, py, pw, 2, c_indigo().0, c_indigo().1, c_indigo().2);
    fb_text(px + 16, py + 12, "Workspace overview", 1, c_amber().0, c_amber().1, c_amber().2);
    let mut i = 0usize;
    while i < 7 {
        let iy = py + 40 + i as u32 * 34;
        let open = !CLOSED[i];
        let sel = i == OV_SEL;
        let row = if sel { t.panel_selected } else { t.panel_item };
        fb_rect(px + 10, iy, pw - 20, 30, row.0, row.1, row.2);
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

/// Paper Glass bottom dock: launchers on the left and high-contrast status chips.
unsafe fn draw_dock() {
    let t = theme();
    let dh = t.dock_height;
    let dy = FB_H - dh;
    fb_rect(0, dy, FB_W, dh, t.dock.0, t.dock.1, t.dock.2);
    fb_rect(0, dy, FB_W, 1, t.highlight.0, t.highlight.1, t.highlight.2);
    fb_rect(0, dy + 1, FB_W, 1, t.dock_border.0, t.dock_border.1, t.dock_border.2);
    let start_x = 16u32;
    fb_rect(start_x, dy + 6, 36, 32, t.window.0, t.window.1, t.window.2);
    draw_outline(start_x, dy + 6, 36, 32, t.dock_border);
    fb_text(start_x + 12, dy + 12, "Z", 2, t.accent.0, t.accent.1, t.accent.2);
    fb_rect(62, dy + 8, 1, 28, t.divider.0, t.divider.1, t.divider.2);
    let pinned = [" >_", "F", "Z", "S", "[]"];
    let mut i = 0usize;
    while i < pinned.len() {
        let bx = 72 + i as u32 * 44;
        let active = match i {
            0 => FOCUS == 0 && !CLOSED[0],
            1 => FOCUS == 3 && !CLOSED[3],
            2 => ZK,
            3 => FOCUS == 4 && !CLOSED[4],
            _ => STORE,
        };
        let fill = if active { t.window } else { t.dock };
        fb_rect(bx, dy + 5, 36, 34, fill.0, fill.1, fill.2);
        if active {
            fb_rect(bx, dy + 40, 36, 2, t.accent.0, t.accent.1, t.accent.2);
        }
        let glyph = pinned[i];
        let gw = glyph.len() as u32 * 8;
        fb_text(bx + (36u32.saturating_sub(gw)) / 2, dy + 14, glyph, 1, t.text.0, t.text.1, t.text.2);
        i += 1;
    }
    // The four capsules share the same border and text colors for consistent contrast.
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
    let net_label = if net_on { "NET UP" } else { "NET OFF" };
    let mut bat_s = [0u8; 10];
    bat_s[..4].copy_from_slice(b"BAT ");
    let bat_len = if bat_ok {
        let percent = bat.min(100);
        if percent == 100 {
            bat_s[4..8].copy_from_slice(b"100%");
            8
        } else {
            bat_s[4] = b'0' + (percent / 10) as u8;
            bat_s[5] = b'0' + (percent % 10) as u8;
            bat_s[6] = b'%';
            7
        }
    } else {
        bat_s[4..6].copy_from_slice(b"AC");
        6
    };
    let bat_label = core::str::from_utf8(&bat_s[..bat_len]).unwrap_or("BAT");
    let t = realtime_secs();
    let secs = t.rem_euclid(86400);
    let hh = ((secs / 3600) as u32 + 5) % 24;
    let mm = ((secs % 3600) / 60) as u32;
    let mut cb = [0u8; 16];
    cb[0] = b'0' + (hh / 10) as u8;
    cb[1] = b'0' + (hh % 10) as u8;
    cb[2] = b':';
    cb[3] = b'0' + (mm / 10) as u8;
    cb[4] = b'0' + (mm % 10) as u8;
    let (_, mo, dd) = crate::shell::civil_from_days(t.div_euclid(86400));
    let months = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    let month = months[if (1..=12).contains(&mo) { (mo - 1) as usize } else { 0 }];
    cb[5] = b' ';
    cb[6] = b'0' + (dd / 10) as u8;
    cb[7] = b'0' + (dd % 10) as u8;
    cb[8] = b' ';
    cb[9..12].copy_from_slice(&month.as_bytes()[..3]);
    let clock_label = core::str::from_utf8(&cb[..12]).unwrap_or("--:-- -- ---");
    let tray_x = FB_W.saturating_sub(380);
    let chip_y = dy + 8;
    draw_status_chip(tray_x, chip_y, 64, net_label);
    draw_status_chip(tray_x + 72, chip_y, 64, "VOL 80%");
    draw_status_chip(tray_x + 144, chip_y, 76, bat_label);
    draw_status_chip(tray_x + 228, chip_y, 136, clock_label);
}

unsafe fn draw_compact_text(x: u32, y: u32, label: &str, scale: u32, color: Rgb) {
    // The 8x8 bitmap cells include side-bearing pixels; a 7px advance at 1x
    // removes the artificial tracking without changing the shared font table.
    let mut cx = x;
    for &ch in label.as_bytes() {
        fb_char(cx, y, ch, scale, color.0, color.1, color.2);
        cx += 7 * scale;
    }
}

unsafe fn draw_status_chip(x: u32, y: u32, w: u32, label: &str) {
    fb_rect(x, y, w, 30, 15, 23, 42);
    draw_outline(x, y, w, 30, (51, 65, 85));
    let text_w = label.len() as u32 * 7;
    draw_compact_text(x + (w.saturating_sub(text_w)) / 2, y + 11, label, 1, (255, 255, 255));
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
    let t = theme();
    let pw = 760u32;
    let ph = 460u32;
    let px = (FB_W - pw) / 2;
    let py = 90u32;
    fb_rect(px + 6, py + 8, pw, ph, t.panel_shadow.0, t.panel_shadow.1, t.panel_shadow.2);
    fb_rect(px, py, pw, ph, t.panel.0, t.panel.1, t.panel.2);
    fb_rect(px, py, pw, 2, c_amber().0, c_amber().1, c_amber().2);
    fb_text(px + 16, py + 12, "Zinkyte", 2, c_text().0, c_text().1, c_text().2);
    let mut eb = [0u8; 32];
    let n = crate::shell::read_file("/etc/zinkte.conf", &mut eb);
    let eng = if n > 0 { core::str::from_utf8(&eb[..n as usize]).unwrap_or("engine zinkyte") } else { "engine zinkyte" };
    fb_text(px + 130, py + 18, eng.trim(), 1, c_dim().0, c_dim().1, c_dim().2);
    // input field
    fb_rect(px + 14, py + 48, pw - 28, 28, t.input.0, t.input.1, t.input.2);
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
    let th = theme();
    let pw = 300u32;
    let ph = 240u32;
    let px = FB_W.saturating_sub(pw + 16);
    let py = FB_H.saturating_sub(44 + ph + 10);
    fb_rect(px + 5, py + 6, pw, ph, th.panel_shadow.0, th.panel_shadow.1, th.panel_shadow.2);
    fb_rect(px, py, pw, ph, th.panel.0, th.panel.1, th.panel.2);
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
            fb_rect(cx - 4, cy - 4, 30, 22, th.panel_selected.0, th.panel_selected.1, th.panel_selected.2);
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
    let t = theme();
    let pw = 720u32;
    let ph = 380u32;
    let px = (FB_W - pw) / 2;
    let py = 120u32;
    fb_rect(px + 6, py + 8, pw, ph, t.panel_shadow.0, t.panel_shadow.1, t.panel_shadow.2);
    fb_rect(px, py, pw, ph, t.panel.0, t.panel.1, t.panel.2);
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

/// Notification center (Cosmic): bell button -> system notifications.
unsafe fn draw_notif() {
    let t = theme();
    let pw = 340u32;
    let ph = 4 * 40 + 52;
    let px = FB_W.saturating_sub(pw + 16);
    let py = 46u32;
    fb_rect(px + 5, py + 6, pw, ph, t.panel_shadow.0, t.panel_shadow.1, t.panel_shadow.2);
    fb_rect(px, py, pw, ph, t.panel.0, t.panel.1, t.panel.2);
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
        fb_rect(px + 10, iy, pw - 20, 34, t.panel_item.0, t.panel_item.1, t.panel_item.2);
        fb_rect(px + 10, iy, 3, 34, c_amber().0, c_amber().1, c_amber().2);
        fb_text(px + 22, iy + 12, items[i], 1, c_text().0, c_text().1, c_text().2);
        i += 1;
    }
    fb_text(px + 14, py + ph - 16, "Esc / click = band", 1, c_dim().0, c_dim().1, c_dim().2);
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
    let t = theme();
    let pw = 320u32;
    let ph = 5 * 34 + 56;
    let px = FB_W.saturating_sub(pw + 16);
    let py = 46u32;
    fb_rect(px + 5, py + 6, pw, ph, t.panel_shadow.0, t.panel_shadow.1, t.panel_shadow.2);
    fb_rect(px, py, pw, ph, t.panel.0, t.panel.1, t.panel.2);
    fb_rect(px, py, pw, 2, c_indigo().0, c_indigo().1, c_indigo().2);
    fb_text(px + 14, py + 12, "Quick settings", 1, c_amber().0, c_amber().1, c_amber().2);
    let (names, vals) = qs_labels();
    let mut i = 0usize;
    while i < 5 {
        let iy = py + 36 + i as u32 * 34;
        let sel = i == QS_SEL;
        let row = if sel { t.panel_selected } else { t.panel_item };
        fb_rect(px + 10, iy, pw - 20, 30, row.0, row.1, row.2);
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
        3 => { QS = false; LAUNCHER = true; crate::zdm::audio::trigger(crate::zdm::audio::AudioCue::PopupOpen, mono_ms()); LAUNCH_SEL = 4; LQLEN = 0; }
        4 => { QS = false; POWER = true; POWER_SEL = 0; crate::zdm::audio::trigger(crate::zdm::audio::AudioCue::PopupOpen, mono_ms()); }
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
    let stats = crate::zdm::ZDM.frame_stats();
    y += 18;
    fb_text(w.x + 12, y, "REPAINT", 1, c_text().0, c_text().1, c_text().2);
    draw_u64(w.x + 82, y, stats.repainted_pixels, c_text());
    fb_text(w.x + 176, y, "px", 1, c_dim().0, c_dim().1, c_dim().2);
    y += 16;
    fb_text(w.x + 12, y, "SCANOUT", 1, c_text().0, c_text().1, c_text().2);
    draw_u64(w.x + 82, y, stats.scanout_bytes, c_text());
    fb_text(w.x + 176, y, "bytes", 1, c_dim().0, c_dim().1, c_dim().2);
    y += 16;
    fb_text(w.x + 12, y, "REGIONS", 1, c_text().0, c_text().1, c_text().2);
    draw_u64(w.x + 82, y, stats.regions as u64, c_text());
    fb_text(w.x + 140, y, if stats.full_redraw { "full" } else { "partial" }, 1, c_dim().0, c_dim().1, c_dim().2);
    y += 16;
    fb_text(w.x + 12, y, "FRAME", 1, c_text().0, c_text().1, c_text().2);
    draw_u64(w.x + 82, y, stats.elapsed_ms, c_text());
    fb_text(w.x + 140, y, "ms", 1, c_dim().0, c_dim().1, c_dim().2);
}

/// About ZikriyonOS panel (Cosmic): system widget pe click.
unsafe fn draw_about() {
    let t = theme();
    let pw = 520u32;
    let ph = 300u32;
    let px = (FB_W - pw) / 2;
    let py = 160u32;
    fb_rect(px + 6, py + 8, pw, ph, t.panel_shadow.0, t.panel_shadow.1, t.panel_shadow.2);
    fb_rect(px, py, pw, ph, t.panel.0, t.panel.1, t.panel.2);
    fb_rect(px, py, pw, 2, c_indigo().0, c_indigo().1, c_indigo().2);
    fb_ppm_transparent_black(px + 20, py + 20, 2, "/usr/share/zikos/logo.ppm");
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
const POWER_ITEMS: [&str; 4] = ["Shut down", "Restart", "Sleep", "Cancel"];

unsafe fn draw_power() {
    let t = theme();
    let pw = 300u32;
    let ph = 232u32;
    let px = (FB_W - pw) / 2;
    let py = 120u32;
    fb_rect(px + 5, py + 6, pw, ph, t.panel_shadow.0, t.panel_shadow.1, t.panel_shadow.2);
    fb_rect(px, py, pw, ph, t.panel.0, t.panel.1, t.panel.2);
    fb_rect(px, py, pw, 2, c_amber().0, c_amber().1, c_amber().2);
    fb_text(px + 18, py + 16, "Power", 2, c_text().0, c_text().1, c_text().2);
    fb_text(px + 18, py + 44, "ZikriyonOS 7.1.0", 1, c_dim().0, c_dim().1, c_dim().2);
    let mut i = 0usize;
    while i < POWER_ITEMS.len() {
        let iy = py + 70 + i as u32 * 36;
        let sel = i == POWER_SEL;
        let row = if sel { t.panel_selected } else { t.panel_item };
        fb_rect(px + 14, iy, pw - 28, 30, row.0, row.1, row.2);
        fb_text(px + 30, iy + 10, POWER_ITEMS[i], 1, t.text.0, t.text.1, t.text.2);
        i += 1;
    }
}

unsafe fn power_choose() {
    match POWER_SEL {
        0 => { POWER = false; crate::shell::run("poweroff"); }
        1 => { POWER = false; crate::shell::run("reboot"); }
        2 => { POWER = false; crate::shell::run("suspend"); }
        _ => { POWER = false; }
    }
    draw_all();
}

/// Shortcut keys overlay (F12).
unsafe fn draw_keys() {
    let t = theme();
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
    fb_rect(px + 5, py + 6, pw, ph, t.panel_shadow.0, t.panel_shadow.1, t.panel_shadow.2);
    fb_rect(px, py, pw, ph, t.panel.0, t.panel.1, t.panel.2);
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
    let t = theme();
    let pw = 170u32;
    let ph = 3 * 28 + 12;
    fb_rect(CTX_X + 4, CTX_Y + 5, pw, ph, t.panel_shadow.0, t.panel_shadow.1, t.panel_shadow.2);
    fb_rect(CTX_X, CTX_Y, pw, ph, t.panel.0, t.panel.1, t.panel.2);
    fb_rect(CTX_X, CTX_Y, pw, 2, c_amber().0, c_amber().1, c_amber().2);
    let mut i = 0usize;
    while i < 3 {
        let iy = CTX_Y + 12 + i as u32 * 28;
        if i == CTX_SEL {
            fb_rect(CTX_X + 5, iy - 3, pw - 10, 24, t.panel_selected.0, t.panel_selected.1, t.panel_selected.2);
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
    let t = theme();
    let body_y = w.y + t.title_height;
    let sidebar_w = 132u32;
    fb_rect(w.x + 1, body_y, sidebar_w, w.h.saturating_sub(t.title_height + 1), t.sidebar.0, t.sidebar.1, t.sidebar.2);
    fb_rect(w.x + sidebar_w, body_y, 1, w.h.saturating_sub(t.title_height), t.divider.0, t.divider.1, t.divider.2);
    let names = ["/home", "/etc", "/root", "/tmp"];
    fb_text(w.x + sidebar_w + 16, body_y + 12, core::str::from_utf8(&FILE_PATH[..FILE_PATH_LEN]).unwrap_or("/home"), 1, c_text().0, c_text().1, c_text().2);
    fb_rect(w.x + sidebar_w + 12, body_y + 29, w.w.saturating_sub(sidebar_w + 24), 1, t.divider.0, t.divider.1, t.divider.2);
    let mut k = 0usize;
    while k < names.len() {
        let sy = body_y + 48 + k as u32 * 30;
        let selected = core::str::from_utf8(&FILE_PATH[..FILE_PATH_LEN]).unwrap_or("") == names[k];
        if selected {
            fb_rect(w.x + 7, sy - 5, sidebar_w - 14, 24, t.selection.0, t.selection.1, t.selection.2);
        }
        fb_rect(w.x + 20, sy + 1, 15, 2, t.folder_tab.0, t.folder_tab.1, t.folder_tab.2);
        fb_rect(w.x + 20, sy + 3, 20, 10, t.folder.0, t.folder.1, t.folder.2);
        fb_rect(w.x + 22, sy + 1, 7, 3, t.folder_highlight.0, t.folder_highlight.1, t.folder_highlight.2);
        fb_text(w.x + 48, sy, names[k], 1, c_text().0, c_text().1, c_text().2);
        k += 1;
    }
    let mut ly = body_y + 48;
    let mut i = 0usize;
    while i < FILE_N {
        if i == FILE_SEL {
            fb_rect(w.x + sidebar_w + 8, ly - 3, w.w.saturating_sub(sidebar_w + 16), 18, t.file_selected.0, t.file_selected.1, t.file_selected.2);
        }
        if let Ok(t) = core::str::from_utf8(&FILE_LINES[i][..FILE_LEN[i]]) {
            fb_text(w.x + sidebar_w + 16, ly, t, 1, c_text().0, c_text().1, c_text().2);
        }
        ly += 22;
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
    let mut ly = w.y + theme().title_height + 10;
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
    let mut ly = w.y + theme().title_height + 10;
    let mut i = 0usize;
    let text = w.body;
    for line in text.lines() {
        if i >= 6 {
            break;
        }
        if i >= 1 && i <= 3 && (i - 1) == SET_SEL {
            let selection = theme().selection;
            fb_rect(w.x + 6, ly - 3, w.w - 12, 14, selection.0, selection.1, selection.2);
        }
        let col = if i >= 1 && i <= 3 { c_text() } else { c_dim() };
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
    while i < LAUNCH_ITEMS.len() {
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
    while i < LAUNCH_ITEMS.len() {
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
    let t = theme();
    // Paper Glass launcher: three-column pinned-app grid.
    let pw = 484u32;
    let px = FB_W.saturating_sub(pw) / 2;
    let py = 90u32;
    let ph = 2 * 64 + 62;
    fb_rect(px + 5, py + 6, pw, ph, t.panel_shadow.0, t.panel_shadow.1, t.panel_shadow.2);
    fb_rect(px, py, pw, ph, t.panel.0, t.panel.1, t.panel.2);
    fb_rect(px, py, pw, 2, c_amber().0, c_amber().1, c_amber().2);
    fb_text(px + 10, py + 8, "ZikriyonOS — apps", 1, c_amber().0, c_amber().1, c_amber().2);
    // search field
    fb_rect(px + 10, py + 26, pw - 20, 20, t.input.0, t.input.1, t.input.2);
    if LQLEN == 0 {
        fb_text(px + 16, py + 32, "type to search...", 1, c_dim().0, c_dim().1, c_dim().2);
    } else {
        fb_text(px + 16, py + 32, core::str::from_utf8(&LQ[..LQLEN]).unwrap_or(""), 1, c_text().0, c_text().1, c_text().2);
    }
    let mut i = 0usize;
    let mut j = 0usize;
    while i < LAUNCH_ITEMS.len() {
        if lq_match(i) {
            let col = j % 4;
            let row = j / 4;
            let tx = px + 10 + col as u32 * 116;
            let ty = py + 56 + row as u32 * 64;
            let sel = i == LAUNCH_SEL;
            let tile = if sel { t.launcher_tile_selected } else { t.launcher_tile };
            fb_rect(tx, ty, 110, 56, tile.0, tile.1, tile.2);
            if sel {
                fb_rect(tx, ty, 110, 2, c_amber().0, c_amber().1, c_amber().2);
            }
            let icon = if sel { t.accent } else { t.icon_colors[i % t.icon_colors.len()] };
            fb_rect(tx + 39, ty + 5, 32, 30, icon.0, icon.1, icon.2);
            let label = LAUNCH_ITEMS[i];
            let label_x = tx + (110u32.saturating_sub(label.len() as u32 * 7)) / 2;
            draw_compact_text(label_x, ty + 42, label, 1, t.text);
            j += 1;
        }
        i += 1;
    }
    if j == 0 {
        fb_text(px + 16, py + 60, "no match", 1, c_dim().0, c_dim().1, c_dim().2);
    }
}

unsafe fn launch_standalone_app(app_id: u16, path: &'static [u8], argv: &'static [&'static [u8]], label: &str) {
    let mut index = 0usize;
    while index < crate::process::MAX_MANAGED_PROCESSES {
        if crate::PROCESS_MANAGER.registry().record_at(index).map(|record| record.app_id == app_id).unwrap_or(false) {
            crate::diag("Zikriyon app is already running.\n");
            return;
        }
        index += 1;
    }
    match crate::PROCESS_MANAGER.spawn(app_id, path, argv, &ZIK_APP_ENVP) {
        Ok(pid) => {
            crate::diag("Zikriyon standalone app launched: ");
            crate::diag(label);
            crate::diag(" (PID ");
            crate::diag_code("", pid as isize);
        }
        Err(_) => crate::diag("Zikriyon standalone app launch failed; check process capacity and initramfs binaries.\n"),
    }
}

/// Dispatch authenticated keyboard input that belongs to the window manager.
/// App-focused keys continue to their ZDS surface; launcher keys are consumed here.
pub unsafe fn handle_zin1_key_event(code: u16, pressed: bool) -> bool {
    if !pressed {
        return false;
    }
    if code == 59 {
        crate::diag("ZDM WM handled ZIN1 F1 press\n");
        crate::zdm::audio::trigger(crate::zdm::audio::AudioCue::PopupOpen, mono_ms());
        LAUNCHER = true;
        LAUNCH_SEL = 0;
        draw_all();
        return true;
    }
    if !LAUNCHER {
        return false;
    }
    match code {
        103 => {
            let mut k = 0usize;
            while k < LAUNCH_ITEMS.len() {
                let candidate = if LAUNCH_SEL == 0 { LAUNCH_ITEMS.len() - 1 } else { LAUNCH_SEL - 1 };
                LAUNCH_SEL = candidate;
                if lq_match(candidate) { break; }
                k += 1;
            }
        }
        108 => {
            let mut k = 0usize;
            while k < LAUNCH_ITEMS.len() {
                LAUNCH_SEL = (LAUNCH_SEL + 1) % LAUNCH_ITEMS.len();
                if lq_match(LAUNCH_SEL) { break; }
                k += 1;
            }
        }
        28 => launch_choose(),
        1 => {
            if LQLEN > 0 { LQLEN = 0; } else { LAUNCHER = false; }
        }
        14 => {
            if LQLEN > 0 { LQLEN -= 1; }
        }
        _ => {
            if let Some(c) = key_char(code) {
                if LQLEN < 20 && (c.is_ascii_alphanumeric() || c == b' ' || c == b'-') {
                    LQ[LQLEN] = c;
                    LQLEN += 1;
                    let mut k = 0usize;
                    while k < LAUNCH_ITEMS.len() {
                        if lq_match(k) { LAUNCH_SEL = k; break; }
                        k += 1;
                    }
                }
            }
        }
    }
    draw_all();
    true
}

unsafe fn launch_choose() {
    match LAUNCH_SEL {
        0 => {
            CLOSED[0] = false;
            MINI[0] = false;
            FOCUS = 0;
        }
        1 => {
            launch_standalone_app(crate::process::PROCESS_APP_ID_FILES, b"/usr/bin/zik-files\0", &ZIK_FILES_ARGV, "Zikriyon Files");
        }
        2 => {
            ZK = true;
            ZK_INLEN = 0;
            ZK_N = 0;
        }
        3 => {
            launch_standalone_app(crate::process::PROCESS_APP_ID_SETTINGS, b"/usr/bin/zik-settings\0", &ZIK_SETTINGS_ARGV, "Settings");
        }
        4 => {
            STORE = true;
            STORE_SEL = 0;
        }
        5 => {
            CLOSED[5] = false;
            MINI[5] = false;
            FOCUS = 5;
        }
        _ => {}
    }
    if !QUIT {
        crate::zdm::audio::trigger(crate::zdm::audio::AudioCue::WindowOpen, mono_ms());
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
    let mut ly = w.y + theme().title_height + 10;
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

fn lerp_color(a: Rgb, b: Rgb, amount: u32) -> Rgb {
    let mix = |x: u8, y: u8| ((x as u32 * (255 - amount) + y as u32 * amount) / 255) as u8;
    (mix(a.0, b.0), mix(a.1, b.1), mix(a.2, b.2))
}

fn blend_color(a: Rgb, b: Rgb, alpha: u32) -> Rgb {
    let mix = |x: u8, y: u8| ((x as u32 * (255 - alpha) + y as u32 * alpha) / 255) as u8;
    (mix(a.0, b.0), mix(a.1, b.1), mix(a.2, b.2))
}

fn paper_wallpaper_pixel(x: u32, y: u32, width: u32, height: u32, wallpaper: Wallpaper, t: Theme) -> Rgb {
    let half = (height / 2).max(1);
    let base = if y < half {
        lerp_color(wallpaper.top, wallpaper.middle, y.saturating_mul(255) / half)
    } else {
        lerp_color(wallpaper.middle, wallpaper.bottom, (y - half).saturating_mul(255) / half)
    };
    if unsafe { THEME_DARK } || width == 0 || height == 0 {
        return base;
    }

    let mut color = base;
    // Broad, low-contrast sky glow: a smooth falloff avoids the old concentric
    // ring outlines and horizontal ribbon bands that looked harsh on VMs.
    let center_x = (width * 76 / 100) as i64;
    let center_y = (height * 24 / 100) as i64;
    let dx = x as i64 - center_x;
    let dy = y as i64 - center_y;
    let radius_sq = dx * dx + dy * dy;
    let radius = (width.max(height) as i64 * 62 / 100).max(1);
    let radius_sq_limit = radius * radius;
    if radius_sq < radius_sq_limit {
        let falloff = ((radius_sq_limit - radius_sq) * 34 / radius_sq_limit) as u32;
        color = blend_color(color, t.ribbon_tints[1], falloff.min(34));
    }
    let lower_dx = x as i64 - (width as i64 * 18 / 100);
    let lower_dy = y as i64 - (height as i64 * 88 / 100);
    let lower_radius_sq = lower_dx * lower_dx + lower_dy * lower_dy;
    let lower_limit = (width as i64 * 48 / 100).pow(2);
    if lower_radius_sq < lower_limit {
        let falloff = ((lower_limit - lower_radius_sq) * 12 / lower_limit) as u32;
        color = blend_color(color, t.ribbon_tints[0], falloff.min(12));
    }
    color
}

/// Draw the bright Paper Glass desktop and its four launch icons.
const WALLBUF_LEN: usize = 1280 * 800 * 4;
static mut WALLBUF: [u8; WALLBUF_LEN] = [0; WALLBUF_LEN];
static mut WALL_READY: bool = false;
static mut WALL_WP: usize = 99;
static mut WALL_DARK: bool = false;
static mut WALL_BLIT_ERROR_REPORTED: bool = false;

unsafe fn draw_desktop() {
    let t = theme();
    let wall = t.wallpapers[WP % 3];
    let dark = THEME_DARK;
    let need = (FB_W as usize) * (FB_H as usize) * 4;
    if need <= WALLBUF_LEN {
        if !WALL_READY || WALL_WP != WP % 3 || WALL_DARK != dark {
            let stride = (FB_W as usize) * 4;
            let mut y = 0u32;
            while y < FB_H {
                let row = (y as usize) * stride;
                let mut x = 0usize;
                while x < FB_W as usize {
                    let color = paper_wallpaper_pixel(x as u32, y, FB_W, FB_H, wall, t);
                    WALLBUF[row + x * 4] = color.2;
                    WALLBUF[row + x * 4 + 1] = color.1;
                    WALLBUF[row + x * 4 + 2] = color.0;
                    WALLBUF[row + x * 4 + 3] = 255;
                    x += 1;
                }
                y += 1;
            }
            WALL_READY = true;
            WALL_WP = WP % 3;
            WALL_DARK = dark;
        }
        let src = core::ptr::addr_of!(WALLBUF).cast::<u8>();
        if !fb_blit_bgrx(src, FB_W, FB_H) && !WALL_BLIT_ERROR_REPORTED {
            crate::shell::put("ZikD: wallpaper framebuffer blit failed\n");
            WALL_BLIT_ERROR_REPORTED = true;
        }
    } else {
        let mut y = 0u32;
        while y < FB_H {
            let mut x = 0u32;
            while x < FB_W {
                let color = paper_wallpaper_pixel(x, y, FB_W, FB_H, wall, t);
                fb_put(x, y, color.0, color.1, color.2);
                x += 1;
            }
            y += 1;
        }
    }
    // Icon coordinates are shared with the mouse hit-test below.
    {
        let names = ["Files", "Zinkyte", "Terminal", "Settings"];
        let glyphs = ["folder", "Z", ">_", "gear"];
        let positions = [(64u32, 64u32), (224, 64), (64, 184), (224, 184)];
        let mut k = 0usize;
        while k < names.len() {
            let (ix, iy) = positions[k];
            draw_icon_tile(ix, iy, t.icon_colors[k], glyphs[k]);
            let label_w = names[k].len() as u32 * 14;
            draw_compact_text(ix + t.icon_size / 2 - label_w / 2, iy + t.icon_size + 9, names[k], 2, (15, 23, 42));
            k += 1;
        }
    }
}

unsafe fn draw_outline(x: u32, y: u32, w: u32, h: u32, color: (u8, u8, u8)) {
    fb_rect(x, y, w, 1, color.0, color.1, color.2);
    fb_rect(x, y + h - 1, w, 1, color.0, color.1, color.2);
    fb_rect(x, y, 1, h, color.0, color.1, color.2);
    fb_rect(x + w - 1, y, 1, h, color.0, color.1, color.2);
}

unsafe fn draw_icon_tile(x: u32, y: u32, base: (u8, u8, u8), glyph: &str) {
    let t = theme();
    let size = t.icon_size;
    let glyph_offset = size.saturating_sub(60) / 2;
    let insets = [8u32, 5, 3, 2, 1, 1, 0];
    let inset_for = |row: u32| {
        let edge = row.min(size.saturating_sub(1).saturating_sub(row));
        insets[edge.min((insets.len() - 1) as u32) as usize]
    };
    let mut row = 0u32;
    while row < size {
        let inset = inset_for(row);
        fb_rect(x + 2 + inset, y + 4 + row, size.saturating_sub(2 + inset * 2), 1,
            t.icon_shadow.0, t.icon_shadow.1, t.icon_shadow.2);
        row += 1;
    }
    row = 0;
    while row < size {
        let inset = inset_for(row);
        fb_rect(x + inset, y + row, size.saturating_sub(inset * 2), 1,
            t.icon_rim.0, t.icon_rim.1, t.icon_rim.2);
        row += 1;
    }
    row = 1;
    while row + 1 < size {
        let inset = inset_for(row);
        let tint = if row < size / 2 { (25u32.saturating_sub(row / 3)) as u8 } else { 0 };
        let fill = (base.0.saturating_add(tint), base.1.saturating_add(tint), base.2.saturating_add(tint));
        fb_rect(x + 1 + inset, y + row, size.saturating_sub(2 + inset * 2), 1, fill.0, fill.1, fill.2);
        row += 1;
    }
    fb_rect(x + 9, y + 5, size - 18, 1, t.highlight.0, t.highlight.1, t.highlight.2);
    if glyph == "folder" {
        fb_rect(x + glyph_offset + 16, y + glyph_offset + 22, 28, 19, t.folder.0, t.folder.1, t.folder.2);
        fb_rect(x + glyph_offset + 16, y + glyph_offset + 19, 14, 6, t.folder_tab.0, t.folder_tab.1, t.folder_tab.2);
        fb_rect(x + glyph_offset + 18, y + glyph_offset + 25, 24, 2, t.folder_highlight.0, t.folder_highlight.1, t.folder_highlight.2);
        fb_text(x + glyph_offset + 25, y + glyph_offset + 28, "F", 1, t.icon_glyph.0, t.icon_glyph.1, t.icon_glyph.2);
    } else if glyph == "gear" {
        let c = t.gear_body;
        fb_rect(x + glyph_offset + 27, y + glyph_offset + 16, 6, 28, c.0, c.1, c.2);
        fb_rect(x + glyph_offset + 16, y + glyph_offset + 27, 28, 6, c.0, c.1, c.2);
        fb_rect(x + glyph_offset + 19, y + glyph_offset + 19, 22, 22, c.0, c.1, c.2);
        fb_rect(x + glyph_offset + 24, y + glyph_offset + 24, 12, 12, t.gear_inner.0, t.gear_inner.1, t.gear_inner.2);
        fb_rect(x + glyph_offset + 27, y + glyph_offset + 27, 6, 6, t.gear_hole.0, t.gear_hole.1, t.gear_hole.2);
    } else {
        let color = if glyph == "Z" { t.text } else { t.icon_glyph };
        let text_w = glyph.len() as u32 * 16;
        fb_text(x + glyph_offset + (60u32.saturating_sub(text_w)) / 2, y + glyph_offset + 22, glyph, 2, color.0, color.1, color.2);
    }
}

unsafe fn draw_u64(x: u32, y: u32, mut value: u64, color: Rgb) {
    let mut digits = [0u8; 20];
    let mut len = 0usize;
    if value == 0 {
        digits[0] = b'0';
        len = 1;
    } else {
        while value > 0 && len < digits.len() {
            digits[len] = b'0' + (value % 10) as u8;
            value /= 10;
            len += 1;
        }
    }
    let mut i = 0usize;
    while i < len / 2 {
        let j = len - 1 - i;
        let temp = digits[i];
        digits[i] = digits[j];
        digits[j] = temp;
        i += 1;
    }
    if let Ok(text) = core::str::from_utf8(&digits[..len]) {
        fb_text(x, y, text, 1, color.0, color.1, color.2);
    }
}

fn parse_kb(line: &str) -> u64 {
    let mut value = 0u64;
    for c in line.bytes() {
        if c.is_ascii_digit() {
            value = value * 10 + (c - b'0') as u64;
        }
    }
    value
}

unsafe fn draw_bar(x: u32, y: u32, w: u32, h: u32, pct: u32) {
    let t = theme();
    fb_rect(x, y, w, h, t.selection.0, t.selection.1, t.selection.2);
    let fill = w * pct.min(100) / 100;
    fb_rect(x, y, fill, h, t.accent.0, t.accent.1, t.accent.2);
}

/// Aero-style window frame with a soft title gradient and multi-step shadow.
unsafe fn draw_window(idx: usize, focused: bool) {
    let w = &WINS[idx];
    let t = theme();
    let title_h = t.title_height;
    let hh = if MINI[idx] { title_h } else { w.h };
    if !MAXED[idx] {
        let mut layer = 0usize;
        while layer < t.shadow.len() {
            let pad = (t.shadow_pad as usize).saturating_sub(layer * 2) as u32;
            let sx = w.x.saturating_sub(pad);
            let sy = w.y.saturating_sub(pad);
            draw_outline(sx, sy, w.w + pad * 2, hh + pad * 2, t.shadow[layer]);
            layer += 1;
        }
    }
    fb_rect(w.x, w.y, w.w, hh, t.window.0, t.window.1, t.window.2);
    let title_bottom = if focused { t.title_bottom } else { lerp_color(t.title_top, t.title_bottom, 150) };
    let mut gy = 0u32;
    while gy < title_h {
        let amount = gy * 255 / title_h.saturating_sub(1).max(1);
        let color = lerp_color(t.title_top, title_bottom, amount);
        fb_rect(w.x + 1, w.y + gy, w.w.saturating_sub(2), 1, color.0, color.1, color.2);
        gy += 1;
    }
    fb_rect(w.x + 1, w.y + 1, w.w.saturating_sub(2), 1, t.highlight.0, t.highlight.1, t.highlight.2);
    fb_rect(w.x + 1, w.y + title_h, w.w.saturating_sub(2), 1, t.divider.0, t.divider.1, t.divider.2);
    let icon_bg = if w.title.starts_with("files") { t.folder_tab } else if w.title.starts_with("zik-sh") { t.icon_colors[2] } else { t.accent };
    fb_rect(w.x + 10, w.y + 8, 16, 16, icon_bg.0, icon_bg.1, icon_bg.2);
    let icon_label = if w.title.starts_with("files") { "F" } else if w.title.starts_with("zik-sh") { ">" } else { "Z" };
    fb_text(w.x + 14, w.y + 12, icon_label, 1, t.icon_glyph.0, t.icon_glyph.1, t.icon_glyph.2);
    if w.title.starts_with("files") {
        let pre: &[u8] = "Files \u{2014} ".as_bytes();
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
        fb_text(w.x + 32, w.y + 12, t, 1, c_text().0, c_text().1, c_text().2);
    } else {
        fb_text(w.x + 32, w.y + 12, w.title, 1, c_text().0, c_text().1, c_text().2);
    }
    let controls_x = w.x + w.w.saturating_sub(90);
    draw_title_button(controls_x, w.y + 4, 0);
    draw_title_button(controls_x + 28, w.y + 4, 1);
    draw_title_button(controls_x + 56, w.y + 4, 2);
    draw_outline(w.x, w.y, w.w, hh, t.border);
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
    let mut ly = w.y + theme().title_height + 10;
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
    let t = theme();
    let fill = if kind == 2 { t.close_bg } else { t.title_top };
    let glyph = if kind == 2 { t.close_glyph } else { t.text };
    fb_rect(x, y, 28, 24, fill.0, fill.1, fill.2);
    draw_outline(x, y, 28, 24, t.border);
    if kind == 0 {
        fb_rect(x + 9, y + 15, 10, 1, glyph.0, glyph.1, glyph.2);
    } else if kind == 1 {
        fb_rect(x + 9, y + 7, 10, 10, glyph.0, glyph.1, glyph.2);
        fb_rect(x + 10, y + 8, 8, 8, fill.0, fill.1, fill.2);
    } else {
        let mut i = 0u32;
        while i < 8 {
            fb_put(x + 10 + i, y + 7 + i, glyph.0, glyph.1, glyph.2);
            fb_put(x + 17 - i, y + 7 + i, glyph.0, glyph.1, glyph.2);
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
    // Re-register a reopened/previously hidden window before raising it in
    // the shared stack, so it can rise above currently visible app surfaces.
    sync_zdm_surfaces();
    let _ = crate::zds::ZDS.set_focus(idx as u32 + 1);
    let _ = crate::zds::ZDS.raise_surface(idx as u32 + 1);
    let _ = crate::zds::ipc::SERVER.sync_focus_to_zdm();
}

/// System overlays and the dock sit above all windows and therefore
/// capture pointer input before it reaches ZDS app surfaces.
unsafe fn wm_overlay_hit(x: u32, y: u32) -> bool {
    let overlay = ZK || STORE || OV || INST || CAL || NOTIF || QS
        || ABOUT || POWER || KEYS || VIEW || CTX || LAUNCHER;
    overlay || y >= FB_H.saturating_sub(theme().dock_height)
}

unsafe fn wm_pointer_captures(x: u32, y: u32) -> bool {
    wm_overlay_hit(x, y) && crate::zds::ZDS.pointer_capture_slot().is_none()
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
        let margin = theme().shadow_pad;
        WINS[idx].x = margin;
        WINS[idx].y = margin;
        WINS[idx].w = FB_W.saturating_sub(margin * 2);
        WINS[idx].h = FB_H.saturating_sub(theme().dock_height + margin * 2);
        MAXED[idx] = true;
        MINI[idx] = false;
    }
}

/// Mirror the live WM state into ZDM's bounded surface registry.
unsafe fn sync_zdm_surfaces() {
    let manager = &mut crate::zdm::ZDM;
    manager.set_screen_size(FB_W, FB_H);

    let backend = crate::display::FbdevBackend::new(FB_W, FB_H, FB_STRIDE, FB_BPP);
    let mut outputs = [crate::display::DisplayOutput::EMPTY; 1];
    let output_count = crate::display::DisplayOutputBackend::enumerate(&backend, &mut outputs);
    let mut output_index = 0usize;
    while output_index < output_count {
        let output = outputs[output_index];
        let display_format = match output.bits_per_pixel {
            32 => Some(crate::zds::ZdsPixelFormat::Bgra32),
            24 => Some(crate::zds::ZdsPixelFormat::Bgr24),
            16 => Some(crate::zds::ZdsPixelFormat::Rgb565),
            _ => None,
        };
        if let Some(format) = display_format {
            let _ = crate::zds::ZDS.sync_display(
                output.id, output.width, output.height, output.stride,
                output.bits_per_pixel, format, true,
            );
        }
        output_index += 1;
    }

    let focused_slot = crate::zds::ZDS.focused_surface_slot().unwrap_or(FOCUS);
    let mut z = 0usize;
    while z < 7 {
        let idx = ORDER[z];
        if idx < 7 {
            let w = &WINS[idx];
            let bounds = crate::compositor::Rect::new(w.x, w.y, w.w, w.h);
            let visible = !CLOSED[idx];
            let zdm_order = manager.get(idx)
                .filter(|surface| surface.visible)
                .map(|surface| surface.z_index)
                .unwrap_or(z);
            let _ = manager.sync_surface(
                idx,
                w.title,
                bounds,
                zdm_order,
                focused_slot == idx,
                visible,
            );
            if visible {
                let zds_order = crate::zds::ZDS.surface(idx)
                    .filter(|surface| surface.visible)
                    .map(|surface| surface.z_index as usize)
                    .unwrap_or(z);
                let _ = crate::zds::ZDS.sync_surface(
                    idx as u32 + 1,
                    idx as u32 + 1,
                    idx,
                    bounds,
                    zds_order,
                    crate::zds::ZdsPixelFormat::Bgra32,
                    true,
                    focused_slot == idx,
                );
            } else {
                let _ = crate::zds::ZDS.unregister_surface(idx as u32 + 1);
            }
        }
        z += 1;
    }
}

/// Render every dirty window into its own transparent BGRA32 surface.
unsafe fn render_zdm_surfaces() {
    let mut i = 0usize;
    while i < 7 {
        let idx = ORDER[i];
        if !CLOSED[idx] {
            if let Some(surface) = crate::zdm::ZDM.get(idx).copied() {
                if surface.dirty && surface.is_allocated() {
                    core::ptr::write_bytes(surface.buffer, 0, surface.buffer_len);
                    crate::fb::fb_clip_clear();
                    crate::fb::fb_target_set(
                        surface.buffer,
                        surface.buffer_width,
                        surface.buffer_height,
                        surface.stride,
                        32,
                        surface.buffer_len,
                        surface.origin_x,
                        surface.origin_y,
                    );
                    draw_window(idx, surface.active);
                    crate::fb::fb_target_set(BACK, FB_W, FB_H, FB_STRIDE, FB_BPP, FB_LEN, 0, 0);
                    crate::zdm::ZDM.mark_rendered(idx);
                }
            }
        }
        i += 1;
    }
}

/// Paint the complete scene through the active framebuffer clip. Every layer is
/// replayed in z-order, so moving/closing a window correctly reveals lower layers.
unsafe fn draw_scene_region() {
    let t = theme();
    draw_desktop();
    let mut scene_order = [0usize; crate::zdm::MAX_ZDM_SURFACES];
    let scene_count = crate::zdm::ZDM.compositor_order(&mut scene_order);
    let mut scene_index = 0usize;
    while scene_index < scene_count {
        let slot = scene_order[scene_index];
        if let Some(surface) = crate::zdm::ZDM.get(slot).copied() {
            if slot < crate::zdm::MAX_ZDM_WM_SURFACES {
                if !CLOSED[slot] {
                    if surface.is_allocated() && !BACK.is_null() {
                        let _ = crate::fb::fb_blit_surface(
                            surface.buffer,
                            surface.stride,
                            surface.buffer_width,
                            surface.buffer_height,
                            surface.origin_x,
                            surface.origin_y,
                        );
                        crate::zdm::ZDM.mark_rendered(slot);
                    } else {
                        draw_window(slot, surface.active);
                    }
                }
            } else if surface.visible && surface.is_allocated() && !BACK.is_null() {
                let blitted = crate::fb::fb_blit_surface(
                    surface.buffer,
                    surface.stride,
                    surface.buffer_width,
                    surface.buffer_height,
                    surface.origin_x,
                    surface.origin_y,
                );
                if slot == 8 && !APP_BLIT_PIXEL_DIAG_EMITTED
                    && surface.bounds.x <= 50 && surface.bounds.y <= 50
                    && surface.bounds.x.saturating_add(surface.bounds.width) > 50
                    && surface.bounds.y.saturating_add(surface.bounds.height) > 50
                {
                    let sample = (50usize).saturating_mul(FB_STRIDE as usize)
                        .saturating_add(50usize.saturating_mul((FB_BPP / 8) as usize));
                    crate::diag_code("ZDM app blit returned: ", blitted as isize);
                    crate::diag_code("ZDM app blit origin x: ", surface.origin_x as isize);
                    crate::diag_code("ZDM app blit origin y: ", surface.origin_y as isize);
                    if sample + 3 < FB_LEN {
                        crate::diag_code("ZDM app blit scene B: ", *BACK.add(sample) as isize);
                        crate::diag_code("ZDM app blit scene G: ", *BACK.add(sample + 1) as isize);
                        crate::diag_code("ZDM app blit scene R: ", *BACK.add(sample + 2) as isize);
                    }
                    APP_BLIT_PIXEL_DIAG_EMITTED = true;
                }
                crate::zdm::ZDM.mark_rendered(slot);
            }
        }
        scene_index += 1;
    }
    fb_text(72, FB_H - 18, "ZikD  ZikWM (Noor)   Tab: focus  F1: apps  F4: close  F5: maximise  drag/corner: move/resize  Esc: quit", 1, c_dim().0, c_dim().1, c_dim().2);
    if LAUNCHER { draw_launcher(); }
    if CTX { draw_cc_text(); }
    if VIEW { draw_view(); }
    if KEYS { draw_keys(); }
    if POWER { draw_power(); }
    if ABOUT { draw_about(); }
    draw_dock();
    if QS { draw_qs(); }
    if NOTIF { draw_notif(); }
    if CAL { draw_cal(); }
    if INST { draw_inst(); }
    if OV { draw_ov(); }
    if STORE { draw_store(); }
    if ZK { draw_zk(); }

    let cx = CUR_X;
    let cy = CUR_Y;
    const CURSOR: [&str; 17] = [
        "X...........", "XX..........", "X#X.........", "X##X........",
        "X###X.......", "X####X......", "X#####X.....", "X######X....",
        "X#######X...", "X########X..", "X#########X.", "X##########X",
        "X#####XXXXX.", "X##X##X.....", "X#X.X##X....", "XX..X##X....",
        "X....X##X...",
    ];
    let mut row_index = 0usize;
    while row_index < CURSOR.len() {
        let row = CURSOR[row_index].as_bytes();
        let mut col = 0usize;
        while col < row.len() {
            if row[col] == b'X' || row[col] == b'#' {
                fb_put(cx + col as u32 + 2, cy + row_index as u32 + 2,
                    t.cursor_shadow.0, t.cursor_shadow.1, t.cursor_shadow.2);
            }
            col += 1;
        }
        row_index += 1;
    }
    row_index = 0;
    while row_index < CURSOR.len() {
        let row = CURSOR[row_index].as_bytes();
        let mut col = 0usize;
        while col < row.len() {
            if row[col] == b'X' {
                fb_put(cx + col as u32, cy + row_index as u32,
                    t.cursor_outline.0, t.cursor_outline.1, t.cursor_outline.2);
            } else if row[col] == b'#' {
                fb_put(cx + col as u32, cy + row_index as u32,
                    t.cursor_fill.0, t.cursor_fill.1, t.cursor_fill.2);
            }
            col += 1;
        }
        row_index += 1;
    }
}

unsafe fn draw_now() {
    let frame_started = mono_ms();
    sync_zdm_surfaces();
    if BACK.is_null() {
        let p = mmap(0, FB_LEN, 3, 0x22, -1, 0);
        if p > 0 {
            BACK = p as *mut u8;
        }
    }

    let overlay_active = LAUNCHER || CTX || VIEW || KEYS || POWER || ABOUT
        || QS || NOTIF || CAL || INST || OV || STORE || ZK;
    if WP != LAST_DRAWN_WP || THEME_DARK != LAST_DRAWN_DARK
        || overlay_active || LAST_OVERLAY_ACTIVE
    {
        crate::zdm::ZDM.damage_full_screen();
    }
    LAST_DRAWN_WP = WP;
    LAST_DRAWN_DARK = THEME_DARK;
    LAST_OVERLAY_ACTIVE = overlay_active;

    if CURSOR_DIRTY {
        if CURSOR_DRAWN {
            crate::zdm::ZDM.damage(crate::compositor::Rect::new(
                LAST_DRAWN_CURSOR_X, LAST_DRAWN_CURSOR_Y, 19, 19,
            ));
        }
        crate::zdm::ZDM.damage(crate::compositor::Rect::new(CUR_X, CUR_Y, 19, 19));
        LAST_DRAWN_CURSOR_X = CUR_X;
        LAST_DRAWN_CURSOR_Y = CUR_Y;
        CURSOR_DRAWN = true;
        CURSOR_DIRTY = false;
    }

    let mut regions = 0u32;
    let mut repainted_pixels = 0u64;
    let mut scanout_bytes = 0u64;
    let mut full_redraw: bool;
    let bytes_per_pixel = (FB_BPP / 8) as u64;

    if !BACK.is_null() {
        render_zdm_surfaces();
        // One-shot live diagnostic for the ZDM app-surface acceptance test.
        // It distinguishes missing ZDS->ZDM registration/pixels from a
        // framebuffer compositing or scanout fault without dumping frame data.
        if !APP_COMPOSITOR_DIAG_EMITTED && crate::zdm::ZDM.allocated_app_slots() >= 4 {
            let mut order = [0usize; crate::zdm::MAX_ZDM_SURFACES];
            let count = crate::zdm::ZDM.compositor_order(&mut order);
            let mut app_count = 0usize;
            let mut order_index = 0usize;
            while order_index < count {
                let slot = order[order_index];
                if slot >= crate::zdm::MAX_ZDM_APP_SURFACES + crate::zdm::MAX_ZDM_WM_SURFACES {
                    crate::diag_code("ZDM compositor invalid slot: ", slot as isize);
                } else if slot >= crate::zdm::MAX_ZDM_WM_SURFACES {
                    app_count += 1;
                    crate::diag_code("ZDM compositor app slot: ", slot as isize);
                    if let Some(surface) = crate::zdm::ZDM.get(slot) {
                        crate::diag_code("ZDM compositor app z-index: ", surface.z_index as isize);
                        if !surface.buffer.is_null() {
                            let sample = if slot == 8 { (10usize * 64 + 10) * 4 }
                                else if slot == 9 { (5usize * 64 + 10) * 4 }
                                else { (10usize * 64 + 10) * 4 };
                            if sample + 3 < surface.buffer_len {
                                crate::diag_code("ZDM app sample B: ", *surface.buffer.add(sample) as isize);
                                crate::diag_code("ZDM app sample G: ", *surface.buffer.add(sample + 1) as isize);
                                crate::diag_code("ZDM app sample R: ", *surface.buffer.add(sample + 2) as isize);
                                crate::diag_code("ZDM app sample A: ", *surface.buffer.add(sample + 3) as isize);
                            }
                        }
                    }
                }
                order_index += 1;
            }
            crate::diag_code("ZDM compositor app count: ", app_count as isize);
            crate::diag_code("ZDM compositor framebuffer width: ", FB_W as isize);
            crate::diag_code("ZDM compositor framebuffer height: ", FB_H as isize);
            APP_COMPOSITOR_DIAG_EMITTED = app_count != 0;
        }
        let queued_full = crate::zdm::ZDM.needs_full_redraw();
        let damage_count = crate::zdm::ZDM.damage_len();
        let fallback_full = queued_full || damage_count == 0;
        full_redraw = fallback_full;
        let region_count = if fallback_full { 1 } else { damage_count };
        let mut flush_failed = false;
        let mut region_index = 0usize;
        while region_index < region_count {
            let rect = if fallback_full {
                crate::compositor::Rect::new(0, 0, FB_W, FB_H)
            } else {
                crate::zdm::ZDM.damage_at(region_index)
                    .unwrap_or(crate::compositor::Rect::new(0, 0, FB_W, FB_H))
            };
            crate::fb::fb_target_set(BACK, FB_W, FB_H, FB_STRIDE, FB_BPP, FB_LEN, 0, 0);
            crate::fb::fb_clip_set(rect.x, rect.y, rect.width, rect.height);
            draw_scene_region();
            // Capture the compositor backbuffer at the first app-pixel acceptance
            // coordinate before scanout. This separates scene composition from
            // framebuffer flush/QEMU screenshot behavior.
            if !APP_SCENE_PIXEL_DIAG_EMITTED
                && rect.x <= 50 && rect.y <= 50
                && rect.x.saturating_add(rect.width) > 50
                && rect.y.saturating_add(rect.height) > 50
                && !BACK.is_null()
            {
                let sample = (50usize).saturating_mul(FB_STRIDE as usize)
                    .saturating_add(50usize.saturating_mul((FB_BPP / 8) as usize));
                if sample + 2 < FB_LEN {
                    crate::diag_code("ZDM scene sample B: ", *BACK.add(sample) as isize);
                    crate::diag_code("ZDM scene sample G: ", *BACK.add(sample + 1) as isize);
                    crate::diag_code("ZDM scene sample R: ", *BACK.add(sample + 2) as isize);
                }
                APP_SCENE_PIXEL_DIAG_EMITTED = true;
            }
            crate::fb::fb_clip_clear();
            if !crate::fb::fb_flush_rect(rect.x, rect.y, rect.width, rect.height) {
                flush_failed = true;
            }
            let area = (rect.width as u64).saturating_mul(rect.height as u64);
            repainted_pixels = repainted_pixels.saturating_add(area);
            scanout_bytes = scanout_bytes.saturating_add(area.saturating_mul(bytes_per_pixel));
            regions = regions.saturating_add(1);
            region_index += 1;
        }
        if flush_failed {
            if !crate::fb::FB.is_null() {
                core::ptr::copy_nonoverlapping(BACK, crate::fb::FB, FB_LEN);
            }
            // A failed regional copy is recovered with one complete scanout copy.
            full_redraw = true;
            regions = 1;
            repainted_pixels = (FB_W as u64).saturating_mul(FB_H as u64);
            scanout_bytes = repainted_pixels.saturating_mul(bytes_per_pixel);
        }
        crate::fb::fb_target_reset();
    } else {
        crate::fb::fb_clip_clear();
        crate::fb::fb_target_reset();
        draw_scene_region();
        full_redraw = true;
        regions = 1;
        repainted_pixels = (FB_W as u64).saturating_mul(FB_H as u64);
        scanout_bytes = repainted_pixels.saturating_mul(bytes_per_pixel);
    }

    crate::zdm::ZDM.record_frame(
        regions,
        repainted_pixels,
        scanout_bytes,
        mono_ms().saturating_sub(frame_started),
        full_redraw,
    );
    crate::zdm::ZDM.finish_legacy_full_redraw();
}

/// Request a redraw (the loop flushes it once per poll cycle — no per-event full redraws).
unsafe fn draw_dock_only() {
    crate::zdm::ZDM.damage(crate::compositor::Rect::new(
        0,
        FB_H.saturating_sub(theme().dock_height.saturating_add(theme().shadow_pad)),
        FB_W,
        theme().dock_height.saturating_add(theme().shadow_pad),
    ));
    DRAW_PENDING = true;
}

/// Generic state/input redraw. The focused surface, dock, and cursor are invalidated.
unsafe fn draw_all() {
    crate::zdm::ZDM.mark_dirty(FOCUS);
    crate::zdm::ZDM.damage(crate::compositor::Rect::new(
        0,
        FB_H.saturating_sub(theme().dock_height.saturating_add(theme().shadow_pad)),
        FB_W,
        theme().dock_height.saturating_add(theme().shadow_pad),
    ));
    CURSOR_DIRTY = true;
    DRAW_PENDING = true;
}

// Transitional versioned-channel migration point: zik-inputd currently writes
// fixed Linux input_event records to these root-only FIFOs; ZDS receives ZIN1.
const WM_KEYBOARD_FIFO: &[u8] = b"/tmp/zikriyon-keyboard.events\0";
const WM_POINTER_FIFO: &[u8] = b"/tmp/zikriyon-pointer.events\0";
const WM_TOUCH_FIFO: &[u8] = b"/tmp/zikriyon-touch.events\0";

unsafe fn create_wm_input_fifo(path: &[u8]) -> isize {
    let _ = crate::sys::unlink(path.as_ptr());
    if crate::sys::mknodat(path.as_ptr(), 0o010600, 0) < 0 { return -1; }
    if crate::sys::chmod(path.as_ptr(), 0o600) < 0 {
        let _ = crate::sys::unlink(path.as_ptr());
        return -1;
    }
    crate::sys::openat(path.as_ptr(), O_RDWR | O_NONBLOCK, 0)
}

unsafe fn reopen_wm_input_fifo(path: &[u8]) -> isize {
    crate::sys::openat(path.as_ptr(), O_RDWR | O_NONBLOCK, 0)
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

/// Query touchscreen ABS_X / ABS_Y calibration before zik-inputd takes ownership.
/// The returned physical descriptor must be closed before the daemon starts.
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

/// Retire an evdev source after EOF or a terminal device error. EAGAIN is
/// deliberately excluded because nonblocking reads use it to end a drain cycle.
unsafe fn retire_evdev_source(device_id: u8) {
    // All GUI input descriptors are FIFO bridges. Physical source lifecycle
    // and ZDS generations are owned exclusively by zik-inputd.
    match device_id {
        0 => { if KFD >= 0 { let _ = close(KFD); } KFD = -1; }
        1 => { if MFD >= 0 { let _ = close(MFD); } MFD = -1; }
        2 => { if TFD >= 0 { let _ = close(TFD); } TFD = -1; }
        _ => {}
    }
    if device_id == 1 || device_id == 2 { CURSOR_DIRTY = true; }
    draw_all();
}

fn evdev_read_is_terminal(n: isize) -> bool {
    n == 0 || n == -5 || n == -9 || n == -19
}

/// Reopen WM FIFO readers after local descriptor errors. Physical device
/// discovery and ZDS source generations are exclusively managed by zik-inputd.
unsafe fn rescan_evdev_sources(now_ms: u64) {
    if now_ms.saturating_sub(LAST_INPUT_RESCAN_MS) < 2000 {
        return;
    }
    LAST_INPUT_RESCAN_MS = now_ms;

    if KFD < 0 { KFD = reopen_wm_input_fifo(WM_KEYBOARD_FIFO); }
    if MFD < 0 { MFD = reopen_wm_input_fifo(WM_POINTER_FIFO); }
    if TFD < 0 { TFD = reopen_wm_input_fifo(WM_TOUCH_FIFO); }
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
            crate::zdm::audio::pump();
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
                    let _ = close(kfd);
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
                        let _ = close(kfd);
                        ioctl(0, 0x4B3A, 0);
                        return true;
                    }
                    pwlen = 0;
                    crate::zdm::audio::trigger(crate::zdm::audio::AudioCue::Alert, mono_ms());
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
    let wall = theme().wallpapers[0];
    let mut y = 0u32;
    while y < FB_H {
        let color = lerp_color(wall.top, wall.bottom, y.saturating_mul(255) / FB_H.saturating_sub(1).max(1));
        fb_rect(0, y, FB_W, 1, color.0, color.1, color.2);
        y += 1;
    }
}

/// ZikDM card: the logo, the user, the password dots and a message.
unsafe fn draw_dm_card(user: &str, pwlen: usize, msg: &str) {
    let t = theme();
    let cw = 420u32;
    let ch = 380u32;
    let cx = (FB_W - cw) / 2;
    let cy = (FB_H - ch) / 2;
    fb_rect(cx + 6, cy + 8, cw, ch, t.panel_shadow.0, t.panel_shadow.1, t.panel_shadow.2);
    fb_rect(cx, cy, cw, ch, t.panel.0, t.panel.1, t.panel.2);
    fb_rect(cx, cy, cw, 2, c_amber().0, c_amber().1, c_amber().2);
    // logo
    fb_ppm_transparent_black(cx + (cw - 160) / 2, cy + 24, 2, "/usr/share/zikos/logo.ppm");
    fb_text(cx + 128, cy + 200, "ZikriyonOS", 2, c_text().0, c_text().1, c_text().2);
    // user row
    fb_text(cx + 40, cy + 250, "user", 1, c_dim().0, c_dim().1, c_dim().2);
    fb_rect(cx + 40, cy + 266, cw - 80, 26, t.login_input.0, t.login_input.1, t.login_input.2);
    fb_text(cx + 50, cy + 275, user, 1, c_text().0, c_text().1, c_text().2);
    // password row: dots
    fb_text(cx + 40, cy + 306, "password", 1, c_dim().0, c_dim().1, c_dim().2);
    fb_rect(cx + 40, cy + 322, cw - 80, 26, t.login_input.0, t.login_input.1, t.login_input.2);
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

unsafe fn ensure_inputd_started() {
    let now = mono_ms();
    if now < INPUTD_RESTART_AFTER_MS { return; }
    if KFD < 0 || MFD < 0 || TFD < 0 {
        INPUTD_RESTART_AFTER_MS = now.saturating_add(1000);
        crate::diag("zik-inputd: WM input FIFO bridge unavailable; retrying\n");
        return;
    }
    if !crate::zds::input_ipc::SERVER.is_listening() {
        if crate::zds::input_ipc::SERVER.start().is_err() {
            INPUTD_RESTART_AFTER_MS = now.saturating_add(1000);
            crate::diag("zik-inputd: input socket unavailable; retrying\n");
            return;
        }
    }
    if crate::INPUTD_LAUNCHED { return; }
    if crate::PROCESS_MANAGER.spawn(
        crate::process::PROCESS_APP_ID_INPUT_SERVICE,
        b"/usr/bin/zik-inputd\0",
        &ZIK_INPUTD_ARGV,
        &ZIK_INPUTD_ENVP,
    ).is_ok() {
        crate::INPUTD_LAUNCHED = true;
        crate::diag("zik-inputd: supervised producer started\n");
    } else {
        INPUTD_RESTART_AFTER_MS = now.saturating_add(1000);
    }
}

pub fn pointer_position() -> (u32, u32) { unsafe { (CUR_X, CUR_Y) } }

/// Run the ZikD display server. Returns when the user presses q or Esc.
pub fn gui_run() {
    unsafe {
        if !fb_open() {
            crate::shell::put("gui: cannot open /dev/fb0 — koi framebuffer nahi. VirtualBox me GRUB menu se\n"); crate::shell::put("     'VirtualBox / safe graphics 1280x800' entry chuno (nomodeset + 1280x800 fb).\n");
            return;
        }
        // boot splash (logo) — right before the desktop draws, so it is always visible
        splash();
        // Start authenticated app and producer endpoints. FIFO readers are
        // created below before zik-inputd opens physical keyboard/mouse devices.
        let _ = crate::zds::ipc::SERVER.start();
        let _ = crate::zds::input_ipc::SERVER.start();
        if !crate::ZDS_PROBE_LAUNCHED {
            if crate::PROCESS_MANAGER.spawn(
                1,
                b"/usr/bin/zds-probe\0",
                &ZDS_PROBE_ARGV,
                &ZDS_PROBE_ENVP,
            ).is_ok() {
                crate::ZDS_PROBE_LAUNCHED = true;
            }
        }
        // /etc/zikrc selects paper-glass by default or keeps the noor-dark option.
        {
            let mut zb = [0u8; 1024];
            let n = crate::shell::read_file("/etc/zikrc", &mut zb);
            if n > 0 {
                let t = core::str::from_utf8(&zb[..n as usize]).unwrap_or("");
                for line in t.lines() {
                    let line = line.trim();
                    if line.starts_with('#') {
                        continue;
                    }
                    if line == "theme dark" || line == "theme noor-dark" {
                        THEME_DARK = true;
                    } else if line == "theme paper-glass" {
                        THEME_DARK = false;
                    } else if line == "fontscale 2" {
                        crate::fb::FONT_BOOST = 2;
                    }
                }
            }
        }
        KFD = create_wm_input_fifo(WM_KEYBOARD_FIFO);
        MFD = create_wm_input_fifo(WM_POINTER_FIFO);
        let touch_calibration_fd = touch_open();
        if touch_calibration_fd >= 0 { let _ = close(touch_calibration_fd); }
        TFD = create_wm_input_fifo(WM_TOUCH_FIFO);
        // zik-inputd exclusively owns physical evdev descriptors. The WM
        // consumes raw input_event records from local FIFO bridges.
        ensure_inputd_started();
        FOCUS = 0;
        CUR_X = FB_W / 2;
        CUR_Y = FB_H / 2;
        settings_build();
        files_load("/home");
        term_push("ZikriyonOS 32.0.0 — ZikD terminal");
        term_push("type a command (e.g. uname, zikfetch, ls) + Enter");
        // take the console out of text mode so fbcon does not draw over our canvas
        ioctl(0, 0x4B3A, 1);
        draw_all();
        crate::zdm::audio::trigger(crate::zdm::audio::AudioCue::OpenOs, mono_ms());
        let mut ev = [0u8; 24];
        loop {
            crate::zdm::audio::pump();
            rescan_evdev_sources(mono_ms());
            let mut exited = [crate::process::ProcessExit {
                pid: 0, app_id: 0, generation: 0, status: 0,
            }; crate::process::MAX_MANAGED_PROCESSES];
            let exited_count = crate::PROCESS_MANAGER.reap_exited(&mut exited);
            let mut exited_index = 0usize;
            while exited_index < exited_count {
                let process = exited[exited_index];
                if process.app_id == crate::process::PROCESS_APP_ID_INPUT_SERVICE {
                    crate::INPUTD_LAUNCHED = false;
                    INPUTD_RESTART_AFTER_MS = mono_ms().saturating_add(1000);
                    crate::diag_code("zik-inputd exited; supervisor will restart it, status: ", process.status as isize);
                }
                if process.app_id == 1 {
                    // Allow a later GUI session to rerun the probe after this
                    // process has exited (including a failed first boot attempt).
                    crate::ZDS_PROBE_LAUNCHED = false;
                    let frame = crate::zdm::ZDM.frame_stats();
                    crate::diag_code("ZDM app frame regions: ", frame.regions as isize);
                    crate::diag_code("ZDM app repainted pixels: ", frame.repainted_pixels as isize);
                    crate::diag_code("ZDM app scanout bytes: ", frame.scanout_bytes as isize);
                    crate::diag_code("ZDM app frame elapsed ms: ", frame.elapsed_ms as isize);
                    crate::diag_code("ZDM app full redraw: ", frame.full_redraw as isize);
                    if process.status & 0x7f == 0 {
                        crate::diag_code("ZDS probe exit code: ", ((process.status >> 8) & 0xff) as isize);
                    } else {
                        crate::diag_code("ZDS probe wait status: ", process.status as isize);
                    }
                }
                crate::zds::ipc::SERVER.process_exited(process.pid, process.generation);
                crate::zds::input_ipc::SERVER.process_exited(process.pid, process.generation);
                exited_index += 1;
            }
            ensure_inputd_started();
            crate::zds::ipc::SERVER.poll(crate::PROCESS_MANAGER.registry());
            crate::zds::input_ipc::SERVER.poll(crate::PROCESS_MANAGER.registry());
            // ZDS surface/pixel/focus operations enqueue ZDM damage independently
            // of evdev input; schedule a compositor pass even on an idle desktop.
            if crate::zdm::ZDM.damage_len() != 0 {
                DRAW_PENDING = true;
            }
            let dock_tick = mono_ms();
            if dock_tick.saturating_sub(LAST_DOCK_TICK_MS) >= 1000 {
                LAST_DOCK_TICK_MS = dock_tick;
                draw_dock_only();
            }
            if DRAW_PENDING {
                DRAW_PENDING = false;
                draw_now();
            }
            // poll keyboard, mouse and touchscreen
            let mut pf = [PollFd { fd: -1, events: 0, revents: 0 };
                3 + crate::zds::ipc::MAX_ZDS_IPC_CLIENTS + 1];
            pf[0] = PollFd { fd: KFD as i32, events: 1, revents: 0 };
            pf[1] = PollFd { fd: MFD as i32, events: 1, revents: 0 };
            pf[2] = PollFd { fd: TFD as i32, events: 1, revents: 0 };
            let nfd = if TFD >= 0 { 3 } else if MFD >= 0 { 2 } else { 1 };
            if KFD < 0 && MFD < 0 && TFD < 0 {
                break;
            }
            if KFD < 0 {
                pf[0] = PollFd { fd: MFD as i32, events: 1, revents: 0 };
                pf[1].fd = -1;
            }
            // ZDS app sockets join the same poll set as physical input. App
            // requests now wake the WM immediately instead of paying one 16 ms
            // frame delay per pixel chunk during initial surface rendering.
            let mut zds_pfds = [PollFd { fd: -1, events: 0, revents: 0 };
                crate::zds::ipc::MAX_ZDS_IPC_CLIENTS + 1];
            let zds_count = crate::zds::ipc::SERVER.append_poll_descriptors(&mut zds_pfds);
            let mut poll_count = nfd;
            let mut zds_index = 0usize;
            while zds_index < zds_count {
                pf[poll_count] = zds_pfds[zds_index];
                poll_count += 1;
                zds_index += 1;
            }
            let pr = poll(pf.as_mut_ptr(), poll_count, 16); // 60 fps input fallback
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
                // The producer socket may become readable just after its poll;
                // the WM evdev reader can already have advanced CUR_X/CUR_Y.
                crate::zds::input_ipc::SERVER.dispatch_events();
                continue;
            }
            // ---- keyboard ----
            if KFD >= 0 && pf[0].revents & 1 != 0 {
                loop {
                    let n = read(KFD, ev.as_mut_ptr(), 24);
                    if n < 24 {
                        if evdev_read_is_terminal(n) {
                            retire_evdev_source(0);
                        }
                        break;
                    }
                    let event = match crate::input::EvdevEvent64::decode(&ev) {
                        Some(event) => event,
                        None => continue,
                    };
                    let etype = event.event_type;
                    let code = event.code;
                    let value = event.value;
                    if etype == 1 && !KEYBOARD_FIFO_DIAG_EMITTED {
                        KEYBOARD_FIFO_DIAG_EMITTED = true;
                        crate::diag_code("ZDM WM keyboard FIFO first key code: ", code as isize);
                        crate::diag_code("ZDM WM keyboard FIFO first key value: ", value as isize);
                    }
                    if etype == 1 && code == 59 && !F1_INPUT_DIAG_EMITTED {
                        F1_INPUT_DIAG_EMITTED = true;
                        crate::diag_code("ZDM WM received F1 value: ", value as isize);
                    }
                    let overlay_focused = ZK || STORE || OV || INST || CAL || NOTIF
                        || QS || ABOUT || POWER || KEYS || VIEW || CTX || LAUNCHER;
                    let system_shortcut = code == 59 || code == 61 || code == 64
                        || code == 65 || code == 88 || (ALT_DOWN && code == 15);
                    if etype == 1 && !overlay_focused && !system_shortcut {
                        // App-facing key delivery now comes from authenticated zik-inputd/ZIN1.
                    }
                    let app_focused = crate::zds::ZDS.focused_surface_slot()
                        .map(|slot| slot >= crate::zds::MAX_ZDS_WM_SURFACES)
                        .unwrap_or(false);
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
                        if STORE { crate::zdm::audio::trigger(crate::zdm::audio::AudioCue::PopupOpen, mono_ms()); }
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
                    if !app_focused && ALT_DOWN && (code == 105 || code == 106) {
                        // Alt+Left / Alt+Right: snap the focused window to half the screen
                        let w = &mut WINS[FOCUS];
                        MAXED[FOCUS] = false;
                        let area_x = theme().shadow_pad;
                        let area_w = FB_W - area_x - 12;
                        let half = (area_w - 6) / 2;
                        w.y = theme().shadow_pad;
                        w.h = FB_H.saturating_sub(theme().dock_height + theme().shadow_pad * 2);
                        w.w = half;
                        w.x = if code == 105 { area_x } else { area_x + half + 6 };
                        draw_all();
                        continue;
                    }
                    if !app_focused && ALT_DOWN && code == 103 {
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
                        if OV { crate::zdm::audio::trigger(crate::zdm::audio::AudioCue::PopupOpen, mono_ms()); }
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
                        if INST { crate::zdm::audio::trigger(crate::zdm::audio::AudioCue::PopupOpen, mono_ms()); }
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
                            103 => { POWER_SEL = if POWER_SEL == 0 { 3 } else { POWER_SEL - 1 }; draw_all(); }
                            108 => { POWER_SEL = (POWER_SEL + 1) % 4; draw_all(); }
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
                                while k < LAUNCH_ITEMS.len() {
                                    let c = if LAUNCH_SEL == 0 { LAUNCH_ITEMS.len() - 1 } else { LAUNCH_SEL - 1 };
                                    LAUNCH_SEL = c;
                                    if lq_match(c) {
                                        break;
                                    }
                                    k += 1;
                                }
                            }
                            108 => {
                                let mut k = 0usize;
                                while k < LAUNCH_ITEMS.len() {
                                    LAUNCH_SEL = (LAUNCH_SEL + 1) % LAUNCH_ITEMS.len();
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
                                        while k < LAUNCH_ITEMS.len() {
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
                        crate::diag_code("ZDM WM handled F1 launcher state: ", LAUNCHER as isize);
                        // F1: toggle the launcher
                        crate::zdm::audio::trigger(crate::zdm::audio::AudioCue::PopupOpen, mono_ms());
                        LAUNCHER = true;
                        LAUNCH_SEL = 0;
                        draw_all();
                        continue;
                    }
                    if code == 88 {
                        // F12: shortcut keys overlay
                        KEYS = !KEYS;
                        if KEYS { crate::zdm::audio::trigger(crate::zdm::audio::AudioCue::PopupOpen, mono_ms()); }
                        draw_all();
                        continue;
                    }
                    if code == 63 && !app_focused {
                        // F5: toggle maximise for the focused window
                        toggle_max(FOCUS);
                        raise_window(FOCUS);
                        draw_all();
                        continue;
                    }
                    if code == 62 && !app_focused {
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
                    // The focused app already received this key through ZDS.
                    // Do not also mutate a background legacy WM window.
                    if app_focused {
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
                    let pointer_device_id = if m_ready { 1 } else { 2 };
                    let n = read(src, ev.as_mut_ptr(), 24);
                    if n < 24 {
                        if evdev_read_is_terminal(n) {
                            retire_evdev_source(pointer_device_id);
                        }
                        break;
                    }
                    let event = match crate::input::EvdevEvent64::decode(&ev) {
                        Some(event) => event,
                        None => continue,
                    };
                    let mut etype = event.event_type;
                    let mut code = event.code;
                    let value = event.value;
                    // touchscreen: absolute X/Y -> screen coords; BTN_TOUCH -> BTN_LEFT
                    if t_ready && etype == 3 {
                        if code == 0 {
                            let x = (value - T_MINX) as i64 * (FB_W as i64 - 1) / (T_MAXX - T_MINX) as i64;
                            CUR_X = if x < 0 { 0 } else if x as u32 >= FB_W { FB_W - 1 } else { x as u32 };
                        } else if code == 1 {
                            let y = (value - T_MINY) as i64 * (FB_H as i64 - 1) / (T_MAXY - T_MINY) as i64;
                            CUR_Y = if y < 0 { 0 } else if y as u32 >= FB_H { FB_H - 1 } else { y as u32 };
                            if !wm_pointer_captures(CUR_X, CUR_Y) {
                            }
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
                            let margin = theme().shadow_pad as i32;
                            w.x = if nx < margin { margin as u32 } else if nx + w.w as i32 > FB_W as i32 { FB_W - w.w } else { nx as u32 };
                            w.y = if ny < 0 { 0 } else if ny + w.h as i32 > FB_H as i32 { FB_H - w.h } else { ny as u32 };
                        }
                        if !wm_pointer_captures(CUR_X, CUR_Y) {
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
                        let pointer_overlay = wm_overlay_hit(CUR_X, CUR_Y);
                        let pointer_captured = wm_pointer_captures(CUR_X, CUR_Y);
                        let capture_slot = crate::zds::ZDS.pointer_capture_slot();
                        let app_hit = match capture_slot {
                            Some(slot) => slot >= crate::zds::MAX_ZDS_WM_SURFACES,
                            None => !pointer_captured
                                && crate::zds::ZDS.hit_test(CUR_X, CUR_Y)
                                    .map(|surface| surface.wm_slot as usize >= crate::zds::MAX_ZDS_WM_SURFACES)
                                    .unwrap_or(false),
                        };
                        if !pointer_captured {
                            if value != 0 {
                                let _ = crate::zds::ipc::SERVER.sync_focus_to_zdm();
                            }
                        }
                        if app_hit || (capture_slot.is_some() && pointer_overlay) { continue; }
                        // right click: desktop context menu
                        if value == 1 && CUR_X >= 62 {
                            CTX = true;
                            CTX_X = if CUR_X + 180 > FB_W { FB_W - 180 } else { CUR_X };
                            CTX_Y = if CUR_Y + 110 > FB_H { FB_H - 110 } else { CUR_Y };
                            CTX_SEL = 0;
                            draw_all();
                        }
                    } else if etype == 1 && code == 272 {
                        let pointer_overlay = wm_overlay_hit(CUR_X, CUR_Y);
                        let pointer_captured = wm_pointer_captures(CUR_X, CUR_Y);
                        let capture_slot = crate::zds::ZDS.pointer_capture_slot();
                        let app_hit = match capture_slot {
                            Some(slot) => slot >= crate::zds::MAX_ZDS_WM_SURFACES,
                            None => !pointer_captured
                                && crate::zds::ZDS.hit_test(CUR_X, CUR_Y)
                                    .map(|surface| surface.wm_slot as usize >= crate::zds::MAX_ZDS_WM_SURFACES)
                                    .unwrap_or(false),
                        };
                        if !pointer_captured {
                            if value != 0 {
                                let _ = crate::zds::ipc::SERVER.sync_focus_to_zdm();
                            }
                        }
                        if app_hit || (capture_slot.is_some() && pointer_overlay) { continue; }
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
                            if LAUNCHER { crate::zdm::audio::trigger(crate::zdm::audio::AudioCue::PopupOpen, mono_ms()); }
                            LAUNCH_SEL = 0;
                            draw_all();
                            continue;
                        }
                        if value == 1 && CUR_Y >= FB_H.saturating_sub(theme().dock_height) {
                            if CUR_X >= 16 && CUR_X < 56 {
                                LAUNCHER = !LAUNCHER;
                                if LAUNCHER { crate::zdm::audio::trigger(crate::zdm::audio::AudioCue::PopupOpen, mono_ms()); }
                                LAUNCH_SEL = 0;
                            } else if CUR_X >= 72 && CUR_X < 72 + 5 * 44 {
                                let slot = ((CUR_X - 72) / 44) as usize;
                                match slot {
                                    0 => { CLOSED[0] = false; MINI[0] = false; FOCUS = 0; raise_window(0); }
                                    1 => { files_load("/home"); CLOSED[3] = false; MINI[3] = false; FOCUS = 3; raise_window(3); }
                                    2 => { ZK = !ZK; ZK_N = 0; }
                                    3 => { CLOSED[4] = false; MINI[4] = false; FOCUS = 4; raise_window(4); }
                                    _ => { STORE = !STORE; STORE_SEL = 0; }
                                }
                            } else if CUR_X >= FB_W.saturating_sub(380) {
                                if CUR_X >= FB_W.saturating_sub(152) {
                                    CAL = !CAL;
                                    if CAL { crate::zdm::audio::trigger(crate::zdm::audio::AudioCue::PopupOpen, mono_ms()); }
                                } else if CUR_X < FB_W.saturating_sub(316) {
                                    NOTIF = !NOTIF;
                                    if NOTIF { crate::zdm::audio::trigger(crate::zdm::audio::AudioCue::Notify, mono_ms()); }
                                    QS = false;
                                } else {
                                    QS = !QS;
                                    if QS { crate::zdm::audio::trigger(crate::zdm::audio::AudioCue::PopupOpen, mono_ms()); }
                                    NOTIF = false;
                                }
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
                        if value == 1 && !CLOSED[3] && CUR_X >= WINS[3].x && CUR_X < WINS[3].x + 132 && CUR_Y >= WINS[3].y + theme().title_height + 43 && CUR_Y < WINS[3].y + theme().title_height + 43 + 4 * 30 {
                            let paths = ["/home", "/etc", "/root", "/tmp"];
                            let k = ((CUR_Y - WINS[3].y - theme().title_height - 43) / 30) as usize;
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
                        if value == 1 && CUR_Y >= FB_H.saturating_sub(theme().dock_height) && CUR_X >= FB_W.saturating_sub(152) {
                            CAL = !CAL;
                            if CAL { crate::zdm::audio::trigger(crate::zdm::audio::AudioCue::PopupOpen, mono_ms()); }
                            draw_all();
                            continue;
                        }
                        if value == 1 && NOTIF {
                            NOTIF = false;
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
                        if value == 1 && ABOUT {
                            ABOUT = false;
                            draw_all();
                            continue;
                        }
                        if value == 1 && POWER {
                            let pw = 300u32;
                            let px = (FB_W - pw) / 2;
                            let py = 120u32;
                            if CUR_X >= px && CUR_X < px + pw && CUR_Y >= py + 70 && CUR_Y < py + 70 + 4 * 36 {
                                POWER_SEL = ((CUR_Y - py - 70) / 36) as usize;
                                power_choose();
                                continue;
                            }
                            POWER = false;
                            draw_all();
                            continue;
                        }
                        let launcher_x = FB_W.saturating_sub(484) / 2;
                        if value == 1 && LAUNCHER && CUR_X >= launcher_x + 10 && CUR_X < launcher_x + 10 + 4 * 116 && CUR_Y >= 146 && CUR_Y < 146 + 2 * 64 {
                            let col = ((CUR_X - launcher_x - 10) / 116) as usize;
                            let row = ((CUR_Y - 146) / 64) as usize;
                            let sel = lq_nth(row * 4 + col);
                            if sel >= 0 {
                                LAUNCH_SEL = sel as usize;
                                launch_choose();
                            }
                            draw_all();
                            continue;
                        }
                        if value == 1 {
                            // ZDS owns app surfaces above the legacy WM and desktop
                            // icons. Panels/dock are handled earlier as higher layers.
                            if crate::zds::ZDS.hit_test(CUR_X, CUR_Y)
                                .map(|surface| surface.wm_slot as usize >= crate::zds::MAX_ZDS_WM_SURFACES)
                                .unwrap_or(false)
                            {
                                continue;
                            }
                            let positions = [(64u32, 64u32), (224, 64), (64, 184), (224, 184)];
                            let mut icon = 0usize;
                            while icon < positions.len() {
                                let (ix, iy) = positions[icon];
                                let size = theme().icon_size;
                                if CUR_X >= ix.saturating_sub(8) && CUR_X < ix + size + 8
                                    && CUR_Y >= iy && CUR_Y < iy + size + 24
                                {
                                    match icon {
                                        0 => { files_load("/home"); CLOSED[3] = false; MINI[3] = false; FOCUS = 3; raise_window(3); }
                                        1 => { ZK = !ZK; ZK_N = 0; }
                                        2 => { CLOSED[0] = false; MINI[0] = false; FOCUS = 0; raise_window(0); }
                                        _ => { CLOSED[4] = false; MINI[4] = false; FOCUS = 4; raise_window(4); }
                                    }
                                    draw_all();
                                    break;
                                }
                                icon += 1;
                            }
                            if icon < positions.len() {
                                continue;
                            }
                        }
                        if value == 1 {
                            // press: focus the window under the cursor; start drag on its title bar
                            let mut hit: i32 = -1;
                            let mut i = 0usize;
                            while i < 7 {
                                if !CLOSED[i] {
                                    let w = &WINS[i];
                                    let hh = if MINI[i] { theme().title_height } else { w.h };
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
                                let buttons_x = w.x + w.w.saturating_sub(90);
                                let min_x = buttons_x;
                                let max_x = buttons_x + 28;
                                let close_x = buttons_x + 56;
                                if CUR_Y >= w.y + 4 && CUR_Y < w.y + 28 {
                                    if CUR_X >= max_x && CUR_X < max_x + 28 {
                                        toggle_max(hi);
                                        raise_window(hi);
                                        draw_all();
                                        continue;
                                    }
                                    if CUR_X >= close_x && CUR_X < close_x + 28 {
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
                                    if CUR_X >= min_x && CUR_X < min_x + 28 {
                                        MINI[hi] = !MINI[hi];
                                        if MINI[hi] {
                                            HSAVE[hi] = w.h;
                                            WINS[hi].h = theme().title_height;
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
                                if CUR_Y >= w.y && CUR_Y < w.y + theme().title_height && !MINI[hi] {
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
                                    let area_x = theme().shadow_pad;
                                    let area_w = FB_W - area_x - 12;
                                    let half = (area_w - 6) / 2;
                                    let w = &mut WINS[wi];
                                    w.y = theme().shadow_pad;
                                    w.h = FB_H.saturating_sub(theme().dock_height + theme().shadow_pad * 2);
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
            crate::zds::input_ipc::SERVER.dispatch_events();
            if quit_requested() {
                break;
            }
        }
        // Close the WM's fallback readers as well as daemon-owned descriptors.
        if KFD >= 0 { let _ = close(KFD); KFD = -1; }
        if MFD >= 0 { let _ = close(MFD); MFD = -1; }
        if TFD >= 0 { let _ = close(TFD); TFD = -1; }
        let _ = crate::sys::unlink(WM_KEYBOARD_FIFO.as_ptr());
        let _ = crate::sys::unlink(WM_POINTER_FIFO.as_ptr());
        let _ = crate::sys::unlink(WM_TOUCH_FIFO.as_ptr());
        // Tear down GUI-owned transports and child services before returning
        // to the shell; PID 1 must not leave an orphan producer or probe behind.
        crate::zds::input_ipc::SERVER.stop();
        crate::zds::ipc::SERVER.stop();
        let _ = crate::PROCESS_MANAGER.terminate_app(
            crate::process::PROCESS_APP_ID_INPUT_SERVICE, 15,
        );
        let _ = crate::PROCESS_MANAGER.terminate_app(1, 15);
        crate::INPUTD_LAUNCHED = false;
        crate::ZDS_PROBE_LAUNCHED = false;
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
        let wall = theme().wallpapers[0];
        let mut y = 0u32;
        while y < FB_H {
            let color = lerp_color(wall.top, wall.bottom, y.saturating_mul(255) / FB_H.saturating_sub(1).max(1));
            fb_rect(0, y, FB_W, 1, color.0, color.1, color.2);
            y += 1;
        }
        // logo (80x80 ppm, scale 3 -> 240x240)
        let lw = 240u32;
        let lx = (FB_W - lw) / 2;
        let ly = (FB_H - lw) / 2 - 40;
        fb_ppm_transparent_black(lx, ly, 3, "/usr/share/zikos/logo.ppm");
        fb_text(lx + 40, ly + lw + 24, "ZikriyonOS", 3, c_text().0, c_text().1, c_text().2);
        fb_text(lx + 46, ly + lw + 70, "ZikOS kernel 7.3.11", 1, c_dim().0, c_dim().1, c_dim().2);
        // progress bar
        let bw = 320u32;
        let bx = (FB_W - bw) / 2;
        let by = FB_H - 90;
        let t = theme();
        fb_rect(bx, by, bw, 4, t.progress_track.0, t.progress_track.1, t.progress_track.2);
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
