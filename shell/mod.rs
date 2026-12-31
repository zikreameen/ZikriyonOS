//! zik-sh — the ZikriyonOS built-in shell. No BusyBox, no libc: pure Rust.
//! v1.1.0: dynamic hostname prompt + hostname, mount, free, dmesg, ps built-ins.

use crate::sys::*;
use core::fmt::{self, Write};

pub const USER: &str = "zikriyon";
pub const DEFAULT_HOSTNAME: &str = "ZIKOS";

// ---------- dynamic prompt hostname ----------

static mut HOST: [u8; 65] = [0; 65];
static mut HOST_LEN: usize = 0;

/// Set the hostname shown in the shell prompt (`zikriyon@<host>:~$`).
pub fn set_prompt_hostname(name: &str) {
    let b = name.as_bytes();
    let n = if b.len() > 64 { 64 } else { b.len() };
    unsafe {
        let mut i = 0;
        while i < n {
            HOST[i] = b[i];
            i += 1;
        }
        HOST[n] = 0;
        HOST_LEN = n;
    }
}

fn prompt_host() -> &'static str {
    unsafe { core::str::from_utf8(&HOST[..HOST_LEN]).unwrap_or(DEFAULT_HOSTNAME) }
}

/// Print the prompt: `zikriyon@<hostname>:~$ `
pub fn print_prompt() {
    put(USER);
    put("@");
    put(prompt_host());
    put(":~$ ");
}

// ---------- tiny stdout writer ----------

pub struct Out;

/// Output file descriptors: fd 1 plus extra consoles added by zik-init
/// (/dev/tty0 and /dev/ttyS0), so everything the shell prints is visible on the
/// screen AND in the serial log, whichever console the kernel made /dev/console.
static mut OUT_FDS: [isize; 4] = [1, -1, -1, -1];

pub fn add_out_fd(fd: isize) {
    unsafe {
        let mut i = 0;
        while i < 4 {
            if OUT_FDS[i] == fd {
                return;
            }
            if OUT_FDS[i] < 0 {
                OUT_FDS[i] = fd;
                return;
            }
            i += 1;
        }
    }
}

/// When >= 0, output goes to this file fd instead of the consoles (`cmd > file`).
static mut REDIR_FD: isize = -1;

/// Write to fd 1 and to every extra console registered with add_out_fd().
pub fn write_out(b: &[u8]) {
    unsafe {
        if REDIR_FD >= 0 {
            let mut off = 0usize;
            while off < b.len() {
                let n = write(REDIR_FD, b.as_ptr().add(off), b.len() - off);
                if n <= 0 {
                    break;
                }
                off += n as usize;
            }
            return;
        }
        let mut i = 0;
        while i < 4 {
            let fd = OUT_FDS[i];
            if fd >= 0 {
                let mut off = 0usize;
                while off < b.len() {
                    let n = write(fd, b.as_ptr().add(off), b.len() - off);
                    if n <= 0 {
                        break;
                    }
                    off += n as usize;
                }
            }
            i += 1;
        }
    }
}

impl Write for Out {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        write_out(s.as_bytes());
        Ok(())
    }
}

#[macro_export]
macro_rules! out {
    ($($arg:tt)*) => {{
        let _ = core::fmt::write(&mut $crate::shell::Out, format_args!($($arg)*));
    }};
}

pub fn put(s: &str) {
    let _ = Out.write_str(s);
}

// ---------- line reading ----------

/// Input fds: fd 0 plus an optional second console (the serial tty), so typing works
/// on the screen keyboard and on the serial console.
pub static mut IN_FDS: [isize; 2] = [0, -1];

pub fn add_in_fd(fd: isize) {
    unsafe {
        if IN_FDS[1] < 0 && fd != IN_FDS[0] {
            IN_FDS[1] = fd;
        }
    }
}

/// Wait until one of the input fds has a byte; returns the ready fd.
unsafe fn wait_input() -> isize {
    if IN_FDS[1] < 0 {
        return IN_FDS[0];
    }
    loop {
        let mut fds = [
            PollFd { fd: IN_FDS[0] as i32, events: 1, revents: 0 },
            PollFd { fd: IN_FDS[1] as i32, events: 1, revents: 0 },
        ];
        let r = poll(fds.as_mut_ptr(), 2, -1);
        if r < 0 {
            return IN_FDS[0];
        }
        if fds[0].revents & 1 != 0 {
            return IN_FDS[0];
        }
        if fds[1].revents & 1 != 0 {
            return IN_FDS[1];
        }
    }
}

/// Last result of read(0): 0 = EOF, negative = errno. Read by zik-init for diagnostics.
pub static mut LAST_READ_ERR: isize = 0;

/// Read one line from stdin (fd 0). Returns None on EOF or on a persistent read error.
///
/// If the read fails with an error (for example when a DRM driver unbinds and the
/// framebuffer console that /dev/console pointed at disappears) we retry briefly
/// (5 x 100 ms) and record the errno in LAST_READ_ERR; zik-init then reports it and
/// re-attaches /dev/console instead of halting at once.
// ---------- v1.10.0: line editing — raw mode, history, Tab, Ctrl keys ----------

const TCGETS: usize = 0x5401;
const TCSETS: usize = 0x5402;

static mut RAW_ON: bool = false;

/// Put the console tty in non-canonical mode (no kernel echo, no signal generation,
/// no IXON flow control) so the shell can see every key: arrows, Tab, Ctrl+C/L/U.
fn enable_raw_mode() {
    unsafe {
        if RAW_ON {
            return;
        }
        let mut any = false;
        let mut i = 0;
        while i < 2 {
            let fd = IN_FDS[i];
            i += 1;
            if fd < 0 {
                continue;
            }
            let mut t = [0u8; 36];
            if ioctl(fd, TCGETS, t.as_mut_ptr() as usize) != 0 {
                continue;
            }
            let mut iflag = u32::from_le_bytes([t[0], t[1], t[2], t[3]]);
            let mut lflag = u32::from_le_bytes([t[12], t[13], t[14], t[15]]);
            // IXON(0x400) ICRNL(0x100) INLCR(0x40) IGNCR(0x80) ISTRIP(0x20) BRKINT(0x2)
            iflag &= !(0x400 | 0x100 | 0x40 | 0x80 | 0x20 | 0x2);
            // ICANON(0x2) ECHO(0x8) ISIG(0x1) IEXTEN(0x8000)
            lflag &= !(0x2 | 0x8 | 0x1 | 0x8000);
            let ib = iflag.to_le_bytes();
            let lb = lflag.to_le_bytes();
            let mut j = 0;
            while j < 4 {
                t[j] = ib[j];
                t[12 + j] = lb[j];
                j += 1;
            }
            if ioctl(fd, TCSETS, t.as_mut_ptr() as usize) == 0 {
                any = true;
            }
        }
        RAW_ON = any;
    }
}

// command history: 16 lines of 128 bytes
const HIST_MAX: usize = 16;
const HIST_LINE: usize = 128;
static mut HIST: [[u8; HIST_LINE]; HIST_MAX] = [[0; HIST_LINE]; HIST_MAX];
static mut HIST_LEN: [usize; HIST_MAX] = [0; HIST_MAX];
static mut HIST_COUNT: usize = 0; // entries stored (<= HIST_MAX)
static mut HIST_POS: usize = 0; // 0 = editing the new line, n = browsing

fn hist_push(line: &[u8]) {
    if line.is_empty() {
        return;
    }
    unsafe {
        if HIST_COUNT == HIST_MAX {
            // shift up
            let mut i = 0;
            while i + 1 < HIST_MAX {
                HIST[i] = HIST[i + 1];
                HIST_LEN[i] = HIST_LEN[i + 1];
                i += 1;
            }
            HIST_COUNT = HIST_MAX - 1;
        }
        let n = if line.len() > HIST_LINE { HIST_LINE } else { line.len() };
        let mut i = 0;
        while i < n {
            HIST[HIST_COUNT][i] = line[i];
            i += 1;
        }
        HIST_LEN[HIST_COUNT] = n;
        HIST_COUNT += 1;
        HIST_POS = 0;
    }
}

fn hist_entry(i: usize) -> &'static [u8] {
    unsafe { &HIST[i][..HIST_LEN[i]] }
}

/// Redraw the line: erase LEN chars, print NEW.
fn replace_line(len: usize, new_line: &[u8]) {
    let mut i = 0;
    while i < len {
        put("\x08 \x08");
        i += 1;
    }
    if let Ok(t) = core::str::from_utf8(new_line) {
        put(t);
    }
}

const BUILTIN_NAMES: [&str; 37] = [
    "help", "clear", "uname", "hostname", "ls", "cat", "echo", "pwd", "cd", "mkdir", "rm",
    "touch", "cp", "mv", "mkfs", "install", "mount", "umount", "chmod", "stat", "df", "sync",
    "free", "dmesg", "ps", "lsblk", "uptime", "date", "hwclock", "sleep", "head", "tail",
    "wc", "grep", "reboot", "poweroff", "suspend", "exit",
];

/// Tab completion: builtin names for the first word, file paths for words with '/'.
fn complete_word(buf: &mut [u8], len: &mut usize) {
    let mut ws = *len;
    while ws > 0 && buf[ws - 1] != b' ' {
        ws -= 1;
    }
    let word = match core::str::from_utf8(&buf[ws..*len]) {
        Ok(w) => w,
        Err(_) => return,
    };
    if word.contains('/') {
        // path completion
        let (dir, pat) = split_glob(word);
        // pattern = pat + '*' (no format! in no_std)
        let mut pb = [0u8; 128];
        let mut plen = 0usize;
        for &ch in pat.as_bytes() {
            if plen < 126 {
                pb[plen] = ch;
                plen += 1;
            }
        }
        pb[plen] = b'*';
        plen += 1;
        let gpat = core::str::from_utf8(&pb[..plen]).unwrap_or("*");
        let mut one: [u8; 256] = [0; 256];
        let mut one_len = 0usize;
        let mut count = 0usize;
        let mut matches = [0u8; 512];
        let mut mlen = 0usize;
        glob_each(&dir, gpat, |name| {
            count += 1;
            one_len = name.len();
            if one_len < 256 {
                one[..one_len].copy_from_slice(name.as_bytes());
            }
            if mlen + name.len() + 1 < matches.len() {
                matches[mlen..mlen + name.len()].copy_from_slice(name.as_bytes());
                mlen += name.len();
                matches[mlen] = b' ';
                mlen += 1;
            }
        });
        if count == 1 {
            // append the rest of the name
            let base = pat.len();
            if one_len > base {
                let mut i = base;
                while i < one_len && *len + 1 < buf.len() {
                    buf[*len] = one[i];
                    *len += 1;
                    i += 1;
                }
                if let Ok(t) = core::str::from_utf8(&one[base..one_len]) {
                    put(t);
                }
            }
        } else if count > 1 {
            put("\n");
            if let Ok(t) = core::str::from_utf8(&matches[..mlen]) {
                out!("{}\n", t);
            }
            print_prompt();
            if let Ok(t) = core::str::from_utf8(&buf[..*len]) {
                put(t);
            }
        }
        return;
    }
    // builtin name completion
    let mut count = 0usize;
    let mut hit: &str = "";
    let mut list = [0u8; 512];
    let mut llen = 0usize;
    for b in BUILTIN_NAMES.iter() {
        if b.starts_with(word) {
            count += 1;
            hit = b;
            if llen + b.len() + 1 < list.len() {
                list[llen..llen + b.len()].copy_from_slice(b.as_bytes());
                llen += b.len();
                list[llen] = b' ';
                llen += 1;
            }
        }
    }
    if count == 1 {
        let rest = &hit[word.len()..];
        if *len + rest.len() < buf.len() {
            buf[*len..*len + rest.len()].copy_from_slice(rest.as_bytes());
            *len += rest.len();
            put(rest);
        }
    } else if count > 1 {
        put("\n");
        if let Ok(t) = core::str::from_utf8(&list[..llen]) {
            out!("{}\n", t);
        }
        print_prompt();
        if let Ok(t) = core::str::from_utf8(&buf[..*len]) {
            put(t);
        }
    }
}

// ---------- v1.11.0: spacebar dual-role keymap (tap = space, hold + chord = copy/cut/paste) ----------

static mut SPACE_HOLD_MS: u64 = 180;
static mut CHORD_COPY: u8 = b'c';
static mut CHORD_CUT: u8 = b'x';
static mut CHORD_PASTE: u8 = b'v';
static mut CLIP: [u8; 512] = [0; 512];
static mut CLIP_LEN: usize = 0;

/// Wait up to `ms` for input on any console fd; returns the ready fd or None on timeout.
unsafe fn wait_input_timeout(ms: i32) -> Option<isize> {
    let mut f = [
        PollFd { fd: IN_FDS[0] as i32, events: 1, revents: 0 },
        PollFd { fd: IN_FDS[1] as i32, events: 1, revents: 0 },
    ];
    let n = if IN_FDS[1] < 0 { 1 } else { 2 };
    let r = poll(f.as_mut_ptr(), n, ms);
    if r > 0 {
        if f[0].revents & 1 != 0 {
            return Some(IN_FDS[0]);
        }
        if n == 2 && f[1].revents & 1 != 0 {
            return Some(IN_FDS[1]);
        }
    }
    None
}

fn clip_set(data: &[u8]) {
    unsafe {
        let n = if data.len() > CLIP.len() { CLIP.len() } else { data.len() };
        CLIP[..n].copy_from_slice(&data[..n]);
        CLIP_LEN = n;
    }
}

fn clip_len() -> usize {
    unsafe { CLIP_LEN }
}

fn clip_get(out: &mut [u8]) -> usize {
    unsafe {
        let n = if CLIP_LEN > out.len() { out.len() } else { CLIP_LEN };
        out[..n].copy_from_slice(&CLIP[..n]);
        n
    }
}

/// `keymap` builtin — set the spacebar dual-role keymap from /etc/zikrc:
///   keymap spacehold 180      (threshold in ms)
///   keymap copy c             (chord key while space is held)
///   keymap cut x
///   keymap paste v
fn cmd_keymap(a1: Option<&str>, a2: Option<&str>) {
    unsafe {
        match a1 {
            Some("spacehold") => {
                let v: u64 = a2.unwrap_or("180").parse().unwrap_or(180);
                if v < 50 {
                    out!("keymap: spacehold must be >= 50 ms\n");
                    return;
                }
                SPACE_HOLD_MS = v;
                out!("keymap: spacehold = {} ms\n", v);
            }
            Some("copy") => {
                if let Some(k) = a2.and_then(|x| x.as_bytes().first().copied()) {
                    CHORD_COPY = k | 0x20;
                    out!("keymap: space + {} = copy\n", CHORD_COPY as char);
                }
            }
            Some("cut") => {
                if let Some(k) = a2.and_then(|x| x.as_bytes().first().copied()) {
                    CHORD_CUT = k | 0x20;
                    out!("keymap: space + {} = cut\n", CHORD_CUT as char);
                }
            }
            Some("paste") => {
                if let Some(k) = a2.and_then(|x| x.as_bytes().first().copied()) {
                    CHORD_PASTE = k | 0x20;
                    out!("keymap: space + {} = paste\n", CHORD_PASTE as char);
                }
            }
            Some("show") | None => {
                out!("keymap: spacehold = {} ms\n", SPACE_HOLD_MS);
                out!("keymap: space + {} = copy\n", CHORD_COPY as char);
                out!("keymap: space + {} = cut\n", CHORD_CUT as char);
                out!("keymap: space + {} = paste\n", CHORD_PASTE as char);
            }
            _ => out!("usage: keymap [spacehold MS | copy KEY | cut KEY | paste KEY | show]\n"),
        }
    }
}

/// Redraw the line after an edit: move from OLD_CUR to the line start, print the new
/// line, erase leftover characters, then put the cursor back at CUR.
fn redraw_line(buf: &[u8], len: usize, cur: usize, old_len: usize, old_cur: usize) {
    let mut i = 0usize;
    while i < old_cur {
        put("\x08");
        i += 1;
    }
    if let Ok(t) = core::str::from_utf8(&buf[..len]) {
        put(t);
    }
    if old_len > len {
        let mut i = 0;
        while i < old_len - len {
            put(" ");
            i += 1;
        }
        let mut i = 0;
        while i < old_len - len {
            put("\x08");
            i += 1;
        }
    }
    let mut i = cur;
    while i < len {
        put("\x08");
        i += 1;
    }
}

pub fn read_line(buf: &mut [u8]) -> Option<usize> {
    enable_raw_mode();
    let mut len = 0usize;
    let mut cur = 0usize; // cursor position inside the line (0..=len)
    let mut c = [0u8; 1];
    let mut read_errors = 0u32;
    let mut pending: i32 = -1; // a byte already read (after a space decision)
    let mut infd: isize = 0;
    unsafe {
        HIST_POS = 0;
    }
    loop {
        let b: u8;
        if pending >= 0 {
            b = pending as u8;
            pending = -1;
        } else {
            infd = unsafe { wait_input() };
            let n = unsafe { read(infd, c.as_mut_ptr(), 1) };
            if n == 0 {
                unsafe {
                    LAST_READ_ERR = 0;
                }
                if len == 0 {
                    return None;
                }
                return Some(len);
            }
            if n < 0 {
                unsafe {
                    LAST_READ_ERR = n;
                }
                read_errors += 1;
                if read_errors > 5 {
                    return None;
                }
                unsafe {
                    sleep_ms(100);
                }
                continue;
            }
            read_errors = 0;
            b = c[0];
        }
        // ---- spacebar dual-role: tap = space, hold >= threshold + chord = copy/cut/paste ----
        if b == b' ' {
            let hold = unsafe { SPACE_HOLD_MS };
            if unsafe { wait_input_timeout(hold as i32) }.is_some() {
                // next key came before the threshold: a plain space, then that key
                let old_len = len;
                let old_cur = cur;
                if len + 1 < buf.len() {
                    let mut i = len;
                    while i > cur {
                        buf[i] = buf[i - 1];
                        i -= 1;
                    }
                    buf[cur] = b' ';
                    len += 1;
                    cur += 1;
                }
                redraw_line(buf, len, cur, old_len, old_cur);
                let mut nb = [0u8; 1];
                let nn = unsafe { read(infd, nb.as_mut_ptr(), 1) };
                if nn == 1 {
                    pending = nb[0] as i32;
                }
                continue;
            }
            // still held: wait for the chord key
            let mut nb = [0u8; 1];
            let nn = unsafe { read(infd, nb.as_mut_ptr(), 1) };
            if nn != 1 {
                continue;
            }
            let k = nb[0] | 0x20;
            let (cc, cx, cv) = unsafe { (CHORD_COPY, CHORD_CUT, CHORD_PASTE) };
            if k == cc {
                let n = len;
                clip_set(&buf[..n]);
                out!("\n[clipboard: copied {} chars]\n", n);
                print_prompt();
                if let Ok(t) = core::str::from_utf8(&buf[..len]) {
                    put(t);
                }
                let mut i = cur;
                while i < len {
                    put("\x08");
                    i += 1;
                }
                continue;
            }
            if k == cx {
                let n = len;
                clip_set(&buf[..n]);
                while len > 0 {
                    len -= 1;
                    put("\x08 \x08");
                }
                cur = 0;
                out!("\n[clipboard: cut {} chars]\n", n);
                print_prompt();
                continue;
            }
            if k == cv {
                let mut tmp = [0u8; 512];
                let m = clip_get(&mut tmp);
                let old_len = len;
                let old_cur = cur;
                let mut i = 0;
                while i < m && len + 1 < buf.len() {
                    let mut j = len;
                    while j > cur {
                        buf[j] = buf[j - 1];
                        j -= 1;
                    }
                    buf[cur] = tmp[i];
                    len += 1;
                    cur += 1;
                    i += 1;
                }
                redraw_line(buf, len, cur, old_len, old_cur);
                continue;
            }
            // not a chord key: emit the space and handle the key normally
            let old_len = len;
            let old_cur = cur;
            if len + 1 < buf.len() {
                let mut i = len;
                while i > cur {
                    buf[i] = buf[i - 1];
                    i -= 1;
                }
                buf[cur] = b' ';
                len += 1;
                cur += 1;
            }
            redraw_line(buf, len, cur, old_len, old_cur);
            pending = nb[0] as i32;
            continue;
        }
        if b == b'\n' || b == b'\r' {
            put("\n");
            hist_push(&buf[..len]);
            return Some(len);
        }
        if b == 0x7f || b == 0x08 {
            // backspace at the cursor
            if cur > 0 {
                let old_len = len;
                let old_cur = cur;
                let mut i = cur - 1;
                while i + 1 < len {
                    buf[i] = buf[i + 1];
                    i += 1;
                }
                len -= 1;
                cur -= 1;
                redraw_line(buf, len, cur, old_len, old_cur);
            }
            continue;
        }
        if b == 0x03 {
            put("^C\n");
            return Some(0);
        }
        if b == 0x0c {
            put("\x1b[2J\x1b[H");
            print_prompt();
            if let Ok(t) = core::str::from_utf8(&buf[..len]) {
                put(t);
            }
            let mut i = cur;
            while i < len {
                put("\x08");
                i += 1;
            }
            continue;
        }
        if b == 0x15 {
            // Ctrl+U: erase the line
            while len > 0 {
                len -= 1;
                put("\x08 \x08");
            }
            cur = 0;
            continue;
        }
        if b == 0x01 {
            // Ctrl+A: home
            while cur > 0 {
                put("\x08");
                cur -= 1;
            }
            continue;
        }
        if b == 0x05 {
            // Ctrl+E: end
            while cur < len {
                if let Ok(t) = core::str::from_utf8(&buf[cur..cur + 1]) {
                    put(t);
                }
                cur += 1;
            }
            continue;
        }
        if b == 0x0b {
            // Ctrl+K: kill to end of line
            if cur < len {
                let old_len = len;
                let old_cur = cur;
                len = cur;
                redraw_line(buf, len, cur, old_len, old_cur);
            }
            continue;
        }
        if b == 0x17 {
            // Ctrl+W: delete the word before the cursor
            if cur > 0 {
                let old_len = len;
                let old_cur = cur;
                let mut start = cur;
                while start > 0 && buf[start - 1] == b' ' {
                    start -= 1;
                }
                while start > 0 && buf[start - 1] != b' ' {
                    start -= 1;
                }
                let del = cur - start;
                let mut i = cur;
                while i < len {
                    buf[i - del] = buf[i];
                    i += 1;
                }
                len -= del;
                cur = start;
                redraw_line(buf, len, cur, old_len, old_cur);
            }
            continue;
        }
        if b == b'\t' {
            complete_word(buf, &mut len);
            cur = len;
            continue;
        }
        if b == 0x1b {
            // escape sequence: ESC [ X  (A up, B down, C right, D left, H home, F end, 3~ delete)
            let mut seq = [0u8; 4];
            let mut got = 0usize;
            while got < 2 {
                let nn = unsafe { read(infd, seq.as_mut_ptr().add(got), 1) };
                if nn <= 0 {
                    break;
                }
                got += 1;
                if got == 1 && seq[0] != b'[' {
                    break;
                }
            }
            if got == 2 && seq[0] == b'[' {
                let k = seq[1];
                if k == b'3' {
                    // ESC [ 3 ~  (delete)
                    let mut tilde = [0u8; 1];
                    let nn = unsafe { read(infd, tilde.as_mut_ptr(), 1) };
                    if nn == 1 && tilde[0] == b'~' && cur < len {
                        let old_len = len;
                        let old_cur = cur;
                        let mut i = cur;
                        while i + 1 < len {
                            buf[i] = buf[i + 1];
                            i += 1;
                        }
                        len -= 1;
                        redraw_line(buf, len, cur, old_len, old_cur);
                    }
                    continue;
                }
                if k == b'C' {
                    // right arrow
                    if cur < len {
                        if let Ok(t) = core::str::from_utf8(&buf[cur..cur + 1]) {
                            put(t);
                        }
                        cur += 1;
                    }
                    continue;
                }
                if k == b'D' {
                    // left arrow
                    if cur > 0 {
                        put("\x08");
                        cur -= 1;
                    }
                    continue;
                }
                if k == b'H' {
                    while cur > 0 {
                        put("\x08");
                        cur -= 1;
                    }
                    continue;
                }
                if k == b'F' {
                    while cur < len {
                        if let Ok(t) = core::str::from_utf8(&buf[cur..cur + 1]) {
                            put(t);
                        }
                        cur += 1;
                    }
                    continue;
                }
                if k == b'A' || k == b'B' {
                    unsafe {
                        if k == b'A' && HIST_POS < HIST_COUNT {
                            HIST_POS += 1;
                            let idx = HIST_COUNT - HIST_POS;
                            let e = hist_entry(idx);
                            let mut copy = [0u8; HIST_LINE];
                            let m = if e.len() < buf.len() { e.len() } else { buf.len() };
                            copy[..m].copy_from_slice(&e[..m]);
                            let old_len = len;
                            let old_cur = cur;
                            buf[..m].copy_from_slice(&copy[..m]);
                            len = m;
                            cur = m;
                            redraw_line(buf, len, cur, old_len, old_cur);
                        } else if k == b'B' && HIST_POS > 0 {
                            HIST_POS -= 1;
                            let old_len = len;
                            let old_cur = cur;
                            if HIST_POS == 0 {
                                len = 0;
                                cur = 0;
                                redraw_line(buf, len, cur, old_len, old_cur);
                            } else {
                                let idx = HIST_COUNT - HIST_POS;
                                let e = hist_entry(idx);
                                let mut copy = [0u8; HIST_LINE];
                                let m = if e.len() < buf.len() { e.len() } else { buf.len() };
                                copy[..m].copy_from_slice(&e[..m]);
                                buf[..m].copy_from_slice(&copy[..m]);
                                len = m;
                                cur = m;
                                redraw_line(buf, len, cur, old_len, old_cur);
                            }
                        }
                    }
                }
            }
            continue;
        }
        // normal character: insert at the cursor
        if len + 1 < buf.len() {
            let old_len = len;
            let old_cur = cur;
            let mut i = len;
            while i > cur {
                buf[i] = buf[i - 1];
                i -= 1;
            }
            buf[cur] = b;
            len += 1;
            cur += 1;
            redraw_line(buf, len, cur, old_len, old_cur);
        }
    }
}

// ---------- path helper ----------

pub struct PathBuf {
    pub buf: [u8; 512],
    pub len: usize,
}

impl PathBuf {
    pub fn new() -> Self {
        PathBuf { buf: [0u8; 512], len: 0 }
    }
    pub fn from(s: &str) -> Self {
        let mut p = PathBuf::new();
        p.push(s);
        p
    }
    pub fn push(&mut self, s: &str) {
        for &b in s.as_bytes() {
            if self.len < 510 {
                self.buf[self.len] = b;
                self.len += 1;
            }
        }
        self.buf[self.len] = 0;
    }
    pub fn as_ptr(&self) -> *const u8 {
        self.buf.as_ptr()
    }
    pub fn as_str(&self) -> &str {
        core::str::from_utf8(&self.buf[..self.len]).unwrap_or("")
    }
}

/// Resolve a user-supplied path against the current directory.
fn resolve(arg: &str) -> PathBuf {
    if arg.starts_with('/') {
        return PathBuf::from(arg);
    }
    let mut cwd = [0u8; 512];
    let r = unsafe { getcwd(cwd.as_mut_ptr(), cwd.len()) };
    let mut p = PathBuf::new();
    if r > 0 {
        p.push(cwd_str(&cwd));
        if p.len > 1 {
            p.push("/");
        }
    }
    p.push(arg);
    p
}

fn cwd_str(buf: &[u8]) -> &str {
    let mut n = 0;
    while n < buf.len() && buf[n] != 0 {
        n += 1;
    }
    core::str::from_utf8(&buf[..n]).unwrap_or("/")
}

// ---------- file helpers ----------

/// Read a whole (small) file into `buf`; returns the number of bytes read or a negative error.
pub fn read_file(path: &str, buf: &mut [u8]) -> isize {
    let p = PathBuf::from(path);
    let fd = unsafe { openat(p.as_ptr(), O_RDONLY, 0) };
    if fd < 0 {
        return fd;
    }
    let mut total = 0usize;
    loop {
        if total >= buf.len() {
            break;
        }
        let n = unsafe { read(fd, buf.as_mut_ptr().add(total), buf.len() - total) };
        if n <= 0 {
            break;
        }
        total += n as usize;
    }
    unsafe {
        close(fd);
    }
    total as isize
}

/// Print a byte slice to stdout.
fn write_all(b: &[u8]) {
    write_out(b);
}

// ---------- /proc helpers ----------

/// Read /proc/<name> and return the text (no allocation: caller passes the buffer).
fn proc_read<'a>(path: &str, buf: &'a mut [u8]) -> Option<&'a str> {
    let n = read_file(path, buf);
    if n <= 0 {
        return None;
    }
    let mut n = n as usize;
    while n > 0 && (buf[n - 1] == b'\n' || buf[n - 1] == b'\r' || buf[n - 1] == 0) {
        n -= 1;
    }
    core::str::from_utf8(&buf[..n]).ok()
}

/// Find "Key:  <number>" in /proc/meminfo-like text; returns the number (kB).
fn meminfo_value(text: &str, key: &str) -> Option<u64> {
    for line in text.split('\n') {
        if let Some(rest) = line.strip_prefix(key) {
            let mut num: u64 = 0;
            let mut seen = false;
            for c in rest.bytes() {
                if c.is_ascii_digit() {
                    num = num * 10 + (c - b'0') as u64;
                    seen = true;
                } else if seen {
                    break;
                }
            }
            if seen {
                return Some(num);
            }
        }
    }
    None
}

// ---------- builtins ----------

fn cmd_help() {
    out!("ZikriyonOS zik-sh — built-in commands:\n");
    out!("  help              show this help\n");
    out!("  clear             clear the screen\n");
    out!("  uname             print kernel information\n");
    out!("  hostname [NAME]   print or set the hostname (updates the prompt)\n");
    out!("  ls [dir|glob]     list directory contents (* and ? patterns work)\n");
    out!("  ls -l [dir]       long listing: mode, size, name\n");
    out!("  ls -R [dir]       recursive listing\n");
    out!("  stat FILE         file details: mode, size, inode, mtime\n");
    out!("  cat FILE          print a file\n");
    out!("  echo ...          print arguments\n");
    out!("  pwd               print working directory\n");
    out!("  cd [dir]          change directory\n");
    out!("  mkdir [-p] DIR    create a directory (with -p: parents too)\n");
    out!("  rm [-r] PATH      remove a file or directory (with -r: whole tree)\n");
    out!("  touch FILE        create an empty file (or update it)\n");
    out!("  cp [-r] SRC DST   copy a file (with -r: a directory tree)\n");
    out!("  mv SRC DST        rename / move a file\n");
    out!("  mkfs DEVICE [ext2]  write FAT16 (default) or an ext2 filesystem on a block device\n");
    out!("  install DEVICE    install ZikriyonOS on DEVICE (FAT16 + /boot + UEFI loader)\n");
    out!("  mount             list mounted filesystems (/proc/mounts)\n");
    out!("  mount DEV DIR [fs]  mount a filesystem (default vfat)\n");
    out!("  umount DIR        unmount a filesystem\n");
    out!("  free              show memory usage (/proc/meminfo)\n");
    out!("  dmesg             show the kernel ring buffer\n");
    out!("  ps                list running processes from /proc\n");
    out!("  lsblk             list block devices (/sys/block)\n");
    out!("  uptime            show uptime from /proc/uptime\n");
    out!("  date              print the current UTC date and time\n");
    out!("  date -s EPOCH     set the system clock (Unix epoch seconds)\n");
    out!("  hwclock [-s]      show the RTC time, or set the system clock from it\n");
    out!("  head [-n N] FILE  print the first N lines (default 10)\n");
    out!("  tail [-n N] FILE  print the last N lines (default 10)\n");
    out!("  wc FILE           count lines, words and bytes\n");
    out!("  chmod MODE FILE   change permissions (MODE is octal, e.g. 755)\n");
    out!("  df                show filesystem usage (statfs)\n");
    out!("  sync              flush buffered filesystem data to disk\n");
    out!("  grep PATTERN FILE print the lines that contain PATTERN\n");
    out!("  cmd1 | cmd2       pipe: feed the output to grep/head/tail/wc/cat (up to 4 stages)\n");
    out!("  set NAME VALUE    set a shell variable; use $NAME in commands (set = list)\n");
    out!("  alias NAME=CMD    define an alias (alias = list, unalias NAME)\n");
    out!("  netinfo           list network interfaces (/sys/class/net)\n");
    out!("  ifconfig DEV IP [MASK]  configure IPv4 on an interface and bring it up\n");
    out!("  ping IP [COUNT]   ICMP echo (raw socket; kernel does ARP/routing)\n");
    out!("  dhcp [DEV]        DHCP client: get IPv4 automatically (DISCOVER/OFFER/REQUEST/ACK)\n");
    out!("  nslookup NAME     DNS A lookup over UDP (/etc/resolv.conf nameserver)\n");
    out!("  wget URL [FILE]   download over http:// (HTTP/1.0) or https:// (TLS 1.3), DNS se host\n");
    out!("  for V in a b c; do CMD; done      loop over words\n");
    out!("  if CMD; then CMD; else CMD; fi    conditional on the exit status ($?)\n");
    out!("  true | false      set the exit status to 0 / 1\n");
    out!("  a; b; c           run several commands on one line\n");
    out!("  source FILE       run a script file\n");
    out!("  whoami | id | users   current user, uid/gid, /etc/passwd users\n");
    out!("  login [USER] | su USER | passwd   log in / switch user / change password\n");
    out!("  persist           save /etc (passwd, zikrc, resolv.conf) to the disk at /mnt\n");
    out!("  restore           copy /mnt/etc back into /etc now\n");
    out!("  log [MESSAGE]     append to /var/log/zikos.log (no args: show it)\n");
    out!("  man COMMAND       one-line description of a builtin\n");
    out!("  ziktest           run the built-in self test suite (PASS/FAIL summary)\n");
    out!("  zos list|search|info|install|installed|remove   package manager (/zos/repo)\n");
    out!("  fb info|clear|rect|text|logo|gui   framebuffer graphics (/dev/fb0)\n");
    out!("  gui [on|off]      start the ZikD display server (ZikWM, Noor); on = autostart at boot\n");
    out!("  zikdm [on|off]    ZikDM login screen before the desktop (user + password)\n");
    out!("  setup             first-boot setup wizard (hostname, timezone, gui autostart, login)\n");
    out!("  splash            boot splash (logo) dikhao\n");
    out!("  zinkyte <query>   Zinkyte browser — search / open a URL (zinkyte engine google)\n");
    out!("  zikfetch          show ZikriyonOS system info\n");
    out!("  ls -R [dir]       recursive directory listing\n");
    out!("  find PATTERN [DIR]  find files by name (glob * and ?)\n");
    out!("  edit FILE         small line editor (. saves, :q quits, :p prints, :w writes)\n");
    out!("  sleep SECONDS     pause for a number of seconds\n");
    out!("  Keys: Tab completes, Up/Down history, Ctrl+C cancel, Ctrl+L clear, Ctrl+U erase line\n");
    out!("  Keymap: tap Space = space; hold Space (>= 180 ms) + C/X/V = copy/cut/paste (keymap ...)\n");
    out!("  reboot            reboot the machine\n");
    out!("  poweroff          power off the machine\n");
    out!("  suspend           suspend to RAM (if supported by kernel/platform)\n");
    out!("  exit              stop zik-sh (halts the machine)\n");
}

fn cmd_uname() {
    let u = uname();
    out!("{} {} {} {} {}\n", cstr(&u.sysname), cstr(&u.nodename), cstr(&u.release), cstr(&u.version), cstr(&u.machine));
}

fn cmd_hostname(arg: Option<&str>) {
    match arg {
        None => {
            let u = uname();
            out!("{}\n", cstr(&u.nodename));
        }
        Some(name) => {
            let b = name.as_bytes();
            if b.is_empty() || b.len() > 64 {
                out!("hostname: invalid name\n");
                return;
            }
            let mut buf = [0u8; 65];
            let mut i = 0;
            while i < b.len() {
                buf[i] = b[i];
                i += 1;
            }
            buf[b.len()] = 0;
            let r = unsafe { sethostname(buf.as_ptr(), b.len()) };
            if r < 0 {
                out!("hostname: cannot set hostname: error {}\n", -r);
                return;
            }
            set_prompt_hostname(name);
            out!("hostname set to {}\n", name);
        }
    }
}


// ---------- file operations (v1.4.0) ----------

fn cmd_touch(arg: Option<&str>) {
    let a = match arg {
        Some(a) => a,
        None => {
            out!("touch: missing file operand\n");
            return;
        }
    };
    let p = resolve(a);
    let fd = unsafe { openat(p.as_ptr(), O_WRONLY | O_CREAT, 0o644) };
    if fd < 0 {
        out!("touch: {}: error {}\n", a, -fd);
        set_status(1);
        return;
    }
    unsafe {
        close(fd);
    }
}

/// Copy a directory tree (cp -r): create DST and copy every entry recursively.
fn copy_tree(src: &str, dst: &str) {
    let ps = PathBuf::from(src);
    let fd = unsafe { openat(ps.as_ptr(), O_RDONLY | O_DIRECTORY, 0) };
    if fd < 0 {
        out!("cp: {}: error {}\n", src, -fd);
        return;
    }
    let pd = PathBuf::from(dst);
    let r = unsafe { mkdir(pd.as_ptr(), 0o755) };
    if r < 0 && r != -17 {
        out!("cp: cannot create directory {}: error {}\n", dst, -r);
        unsafe {
            close(fd);
        }
        return;
    }
    let mut buf = [0u8; 4096];
    loop {
        let n = unsafe { getdents64(fd, buf.as_mut_ptr(), buf.len()) };
        if n <= 0 {
            break;
        }
        let mut off = 0usize;
        while off < n as usize {
            let reclen = u16::from_le_bytes([buf[off + 16], buf[off + 17]]) as usize;
            let dtype = buf[off + 18];
            let name_b = &buf[off + 19..off + reclen];
            let mut nl = 0;
            while nl < name_b.len() && name_b[nl] != 0 {
                nl += 1;
            }
            if let Ok(name) = core::str::from_utf8(&name_b[..nl]) {
                if name != "." && name != ".." {
                    let mut sp = PathBuf::from(src);
                    sp.push("/");
                    sp.push(name);
                    let mut dp = PathBuf::from(dst);
                    dp.push("/");
                    dp.push(name);
                    if dtype == 4 {
                        copy_tree(sp.as_str(), dp.as_str());
                    } else {
                        let _ = copy_one(sp.as_str(), dp.as_str());
                    }
                }
            }
            off += reclen;
        }
    }
    unsafe {
        close(fd);
    }
}

/// Copy one regular file; returns bytes copied or a negative errno.
fn copy_one(s: &str, d: &str) -> isize {
    let ps = PathBuf::from(s);
    let pd = PathBuf::from(d);
    let fi = unsafe { openat(ps.as_ptr(), O_RDONLY, 0) };
    if fi < 0 {
        return fi;
    }
    let fo = unsafe { openat(pd.as_ptr(), O_WRONLY | O_CREAT | O_TRUNC, 0o644) };
    if fo < 0 {
        unsafe {
            close(fi);
        }
        return fo;
    }
    let mut buf = [0u8; 4096];
    let mut total = 0isize;
    loop {
        let n = unsafe { read(fi, buf.as_mut_ptr(), buf.len()) };
        if n <= 0 {
            break;
        }
        let mut off = 0usize;
        while off < n as usize {
            let w = unsafe { write(fo, buf.as_ptr().add(off), n as usize - off) };
            if w <= 0 {
                break;
            }
            off += w as usize;
        }
        total += n as isize;
    }
    unsafe {
        close(fi);
        close(fo);
    }
    total
}

fn cmd_cp(arg: Option<&str>, arg2: Option<&str>, arg3: Option<&str>) {
    let (recursive, src, dst) = if arg == Some("-r") || arg == Some("-R") {
        (true, arg2, arg3)
    } else {
        (false, arg, arg2)
    };
    let (s, d) = match (src, dst) {
        (Some(s), Some(d)) => (s, d),
        _ => {
            out!("usage: cp [-r] SRC DST\n");
            return;
        }
    };
    if recursive {
        let ps = resolve(s);
        let pd = resolve(d);
        copy_tree(ps.as_str(), pd.as_str());
        out!("copied tree {} -> {}\n", s, d);
        return;
    }
    let ps = resolve(s);
    let pd = resolve(d);
    let fi = unsafe { openat(ps.as_ptr(), O_RDONLY, 0) };
    if fi < 0 {
        out!("cp: {}: error {}\n", s, -fi);
        set_status(1);
        return;
    }
    let fo = unsafe { openat(pd.as_ptr(), O_WRONLY | O_CREAT | O_TRUNC, 0o644) };
    if fo < 0 {
        out!("cp: {}: error {}\n", d, -fo);
        unsafe {
            close(fi);
        }
        return;
    }
    let mut buf = [0u8; 4096];
    let mut total = 0usize;
    loop {
        let n = unsafe { read(fi, buf.as_mut_ptr(), buf.len()) };
        if n < 0 {
            out!("cp: read error {}\n", -n);
            break;
        }
        if n == 0 {
            break;
        }
        let mut off = 0usize;
        while off < n as usize {
            let w = unsafe { write(fo, buf.as_ptr().add(off), n as usize - off) };
            if w <= 0 {
                out!("cp: write error {}\n", -w);
                off = n as usize;
                break;
            }
            off += w as usize;
        }
        total += n as usize;
    }
    unsafe {
        close(fi);
        close(fo);
    }
    out!("copied {} -> {} ({} bytes)\n", s, d, total);
}

fn cmd_mv(src: Option<&str>, dst: Option<&str>) {
    let (s, d) = match (src, dst) {
        (Some(s), Some(d)) => (s, d),
        _ => {
            out!("usage: mv SRC DST\n");
            return;
        }
    };
    let ps = resolve(s);
    let pd = resolve(d);
    let r = unsafe { rename(ps.as_ptr(), pd.as_ptr()) };
    if r == 0 {
        return;
    }
    // fallback: copy then remove the source (e.g. across filesystems)
    cmd_cp(Some(s), Some(d), None);
    let u = unsafe { unlink(ps.as_ptr()) };
    if u < 0 {
        out!("mv: could not remove {}: error {}\n", s, -u);
    }
}

// ---------- FAT16 formatter (mkfs) ----------

fn put16(b: &mut [u8], off: usize, v: u16) {
    b[off] = v as u8;
    b[off + 1] = (v >> 8) as u8;
}

fn put32(b: &mut [u8], off: usize, v: u32) {
    b[off] = v as u8;
    b[off + 1] = (v >> 8) as u8;
    b[off + 2] = (v >> 16) as u8;
    b[off + 3] = (v >> 24) as u8;
}

/// Pick a FAT16 geometry for a disk of `total` 512-byte sectors:
/// returns (sectors per cluster, FAT size in sectors).
fn fat16_geometry(total: u64) -> Option<(u32, u32)> {
    for spc in [1u32, 2, 4, 8, 16, 32, 64, 128] {
        let mut fatsz: u64 = 1;
        let mut clusters = 0u64;
        let mut fits = false;
        for _ in 0..32 {
            let data = total.saturating_sub(1 + 2 * fatsz + 32);
            clusters = data / spc as u64;
            let need = ((clusters + 2) * 2 + 511) / 512;
            if need <= fatsz {
                fits = true;
                break;
            }
            fatsz = need;
        }
        if fits && clusters >= 4085 && clusters <= 65524 {
            return Some((spc, fatsz as u32));
        }
    }
    None
}

unsafe fn pwrite_all(fd: isize, buf: *const u8, len: usize, off: u64) -> isize {
    let mut done = 0usize;
    while done < len {
        let n = pwrite64(fd, buf.add(done), len - done, off + done as u64);
        if n <= 0 {
            return -1;
        }
        done += n as usize;
    }
    len as isize
}

/// Write a FAT16 filesystem on block device `a`. Returns 0 on success or a negative errno.
fn format_fat16(a: &str) -> isize {
    let a = a.trim_end_matches('/');
    let name = a.rsplit('/').next().unwrap_or(a);
    let mut p = PathBuf::from("/sys/block/");
    p.push(name);
    p.push("/size");
    let mut sb = [0u8; 64];
    let total: u64 = match proc_read(p.as_str(), &mut sb) {
        Some(s) => s.trim().parse().unwrap_or(0),
        None => 0,
    };
    if total < 8192 {
        out!("mkfs: {}: not a block device or too small\n", a);
        return -19;
    }
    format_fat16_at(a, 0, total)
}

/// Write a FAT16 filesystem at byte offset BASE on device A, covering TOTAL sectors.
/// (Used by `install DEVICE part` to format the partition starting at LBA 2048.)
fn format_fat16_at(a: &str, base: u64, total: u64) -> isize {
    let a = a.trim_end_matches('/');
    if total < 8192 {
        out!("mkfs: {}: partition too small for FAT16\n", a);
        return -19;
    }
    let (spc, fatsz) = match fat16_geometry(total) {
        Some(g) => g,
        None => {
            out!("mkfs: {}: size not supported by FAT16\n", a);
            return -22;
        }
    };
    let path = PathBuf::from(a);
    let fd = unsafe { openat(path.as_ptr(), O_RDWR, 0) };
    if fd < 0 {
        out!("mkfs: cannot open {}: error {}\n", a, -fd);
        return fd;
    }

    let mut bs = [0u8; 512];
    bs[0] = 0xEB;
    bs[1] = 0x3C;
    bs[2] = 0x90;
    bs[3..11].copy_from_slice(b"ZIKRIYON");
    put16(&mut bs, 11, 512);
    bs[13] = spc as u8;
    put16(&mut bs, 14, 1);
    bs[16] = 2;
    put16(&mut bs, 17, 512);
    put16(&mut bs, 19, if total < 65536 { total as u16 } else { 0 });
    bs[21] = 0xF8;
    put16(&mut bs, 22, fatsz as u16);
    put16(&mut bs, 24, 63);
    put16(&mut bs, 26, 255);
    put32(&mut bs, 28, (base / 512) as u32); // hidden sectors = partition start LBA
    put32(&mut bs, 32, total as u32);
    bs[36] = 0x80;
    bs[38] = 0x29;
    put32(&mut bs, 39, 0x5A494B4F);
    bs[43..54].copy_from_slice(b"ZIKRIYONOS ");
    bs[54..62].copy_from_slice(b"FAT16   ");
    bs[510] = 0x55;
    bs[511] = 0xAA;

    let mut fat0 = [0u8; 512];
    fat0[0] = 0xF8;
    fat0[1] = 0xFF;
    fat0[2] = 0xFF;
    fat0[3] = 0xFF;
    let zeros = [0u8; 512];

    unsafe {
        pwrite_all(fd, bs.as_ptr(), 512, base);
        pwrite_all(fd, fat0.as_ptr(), 512, base + 512);
        for i in 1..fatsz as u64 {
            pwrite_all(fd, zeros.as_ptr(), 512, base + (1 + i) * 512);
        }
        let f2 = base + (1 + fatsz as u64) * 512;
        pwrite_all(fd, fat0.as_ptr(), 512, f2);
        for i in 1..fatsz as u64 {
            pwrite_all(fd, zeros.as_ptr(), 512, f2 + i * 512);
        }
        let root = base + (1 + 2 * fatsz as u64) * 512;
        for i in 0..32u64 {
            pwrite_all(fd, zeros.as_ptr(), 512, root + i * 512);
        }
        close(fd);
    }
    out!(
        "mkfs: FAT16 on {} — {} sectors, {} sectors/cluster, FAT {} sectors\n",
        a, total, spc, fatsz
    );
    0
}


/// Write an ext2 filesystem (rev 1, 1 KiB blocks, 8192 blocks/group, 1024 inodes/group)
/// on block device `a`. Layout: block 0 boot, block 1 superblock, block 2 group
/// descriptors, then per group: block bitmap, inode bitmap, 128-block inode table.
fn format_ext2(a: &str) -> isize {
    let a = a.trim_end_matches('/');
    let name = a.rsplit('/').next().unwrap_or(a);
    let mut p = PathBuf::from("/sys/block/");
    p.push(name);
    p.push("/size");
    let mut sbuf = [0u8; 64];
    let sectors: u64 = match proc_read(p.as_str(), &mut sbuf) {
        Some(s) => s.trim().parse().unwrap_or(0),
        None => 0,
    };
    if sectors < 8192 {
        out!("mkfs: {}: not a block device or too small\n", a);
        return -19;
    }
    let blocks: u32 = (sectors * 512 / 1024) as u32;
    if blocks < 4096 {
        out!("mkfs: {}: too small for ext2\n", a);
        return -22;
    }
    let bpg: u32 = 8192;
    let ngroups: u32 = (blocks - 1 + bpg - 1) / bpg;
    let ipg: u32 = 1024;
    let itb: u32 = 128; // inode table blocks per group
    let root_block: u32 = 5 + itb;

    let path = PathBuf::from(a);
    let fd = unsafe { openat(path.as_ptr(), O_RDWR, 0) };
    if fd < 0 {
        out!("mkfs: cannot open {}: error {}\n", a, -fd);
        return fd;
    }
    let now = unsafe { realtime_secs() } as u32;
    let zeros = [0u8; 1024];

    // free-block totals
    let mut free_blocks: u32 = 0;
    let mut g = 0u32;
    while g < ngroups {
        let start = 1 + g * bpg;
        let count = if blocks - start > bpg { bpg } else { blocks - start };
        let used = if g == 0 { 4 + itb + 1 } else { 4 + itb };
        free_blocks += count - used;
        g += 1;
    }
    let total_inodes = ngroups * ipg;

    // ---- superblock (block 1) ----
    let mut sb = [0u8; 1024];
    put32(&mut sb, 0, total_inodes);
    put32(&mut sb, 4, blocks);
    put32(&mut sb, 8, 0);
    put32(&mut sb, 12, free_blocks);
    put32(&mut sb, 16, total_inodes - 10);
    put32(&mut sb, 20, 1); // s_first_data_block
    put32(&mut sb, 24, 0); // 1024-byte blocks
    put32(&mut sb, 28, 0);
    put32(&mut sb, 32, bpg);
    put32(&mut sb, 36, bpg);
    put32(&mut sb, 40, ipg);
    put32(&mut sb, 48, now); // s_wtime
    put16(&mut sb, 54, 0xFFFF);
    put16(&mut sb, 56, 0xEF53); // s_magic
    put16(&mut sb, 58, 1); // s_state
    put16(&mut sb, 60, 1); // s_errors
    put32(&mut sb, 64, now); // s_lastcheck
    put32(&mut sb, 76, 1); // s_rev_level
    put32(&mut sb, 84, 11); // s_first_ino
    put16(&mut sb, 88, 128); // s_inode_size
    put16(&mut sb, 90, 0);
    put32(&mut sb, 92, 0); // feature_compat
    put32(&mut sb, 96, 2); // feature_incompat: FILETYPE
    put32(&mut sb, 100, 0); // feature_ro_compat
    let uuid: [u8; 16] = [0x5A, 0x49, 0x4B, 0x4F, 0x53, 0x31, 0x38, 0x30, 0x5A, 0x49, 0x4B, 0x52, 0x49, 0x59, 0x4F, 0x4E];
    sb[104..120].copy_from_slice(&uuid);
    sb[120..130].copy_from_slice(b"ZIKRIYONOS");
    put32(&mut sb, 264, now); // s_mkfs_time

    // ---- group descriptor table (block 2) ----
    let mut gdt = [0u8; 1024];
    let mut i = 0u32;
    while i < ngroups {
        let start = 1 + i * bpg;
        let count = if blocks - start > bpg { bpg } else { blocks - start };
        let used = if i == 0 { 4 + itb + 1 } else { 4 + itb };
        let bb = if i == 0 { 3 } else { start + 2 };
        let ib = if i == 0 { 4 } else { start + 3 };
        let it = if i == 0 { 5 } else { start + 4 };
        let o = (i * 32) as usize;
        put32(&mut gdt, o, bb);
        put32(&mut gdt, o + 4, ib);
        put32(&mut gdt, o + 8, it);
        put16(&mut gdt, o + 12, (count - used) as u16);
        put16(&mut gdt, o + 14, if i == 0 { (ipg - 10) as u16 } else { ipg as u16 });
        put16(&mut gdt, o + 16, if i == 0 { 1 } else { 0 }); // used_dirs
        i += 1;
    }

    // ---- root inode (inode 2) and root directory block ----
    let mut ino = [0u8; 128];
    put16(&mut ino, 0, 0x41ED); // drwxr-xr-x
    put32(&mut ino, 4, 1024);
    put32(&mut ino, 8, now);
    put32(&mut ino, 12, now);
    put32(&mut ino, 16, now);
    put16(&mut ino, 26, 2);
    put32(&mut ino, 28, 2);
    put32(&mut ino, 40, root_block);

    let mut dir = [0u8; 1024];
    put32(&mut dir, 0, 2);
    put16(&mut dir, 4, 12);
    dir[6] = 1;
    dir[7] = 2;
    dir[8] = b'.';
    put32(&mut dir, 12, 2);
    put16(&mut dir, 16, 1012);
    dir[18] = 2;
    dir[19] = 2;
    dir[20] = b'.';
    dir[21] = b'.';

    unsafe {
        pwrite_all(fd, zeros.as_ptr(), 1024, 0); // boot block
        pwrite_all(fd, sb.as_ptr(), 1024, 1024); // superblock
        pwrite_all(fd, gdt.as_ptr(), 1024, 2048); // group descriptors
        let mut gi = 0u32;
        while gi < ngroups {
            let start = 1 + gi * bpg;
            let bb = if gi == 0 { 3 } else { start + 2 };
            let ib = if gi == 0 { 4 } else { start + 3 };
            let it = if gi == 0 { 5 } else { start + 4 };
            let mut bm = [0u8; 1024];
            let used = if gi == 0 { 4 + itb + 1 } else { 4 + itb };
            let mut k = 0u32;
            while k < used {
                bm[(k / 8) as usize] |= 1 << (k % 8);
                k += 1;
            }
            // the last group can be shorter than bpg blocks: the padding bits at the
            // end of its block bitmap must be set (ext4 checks this)
            let gcount = if blocks - start > bpg { bpg } else { blocks - start };
            let mut k2 = gcount;
            while k2 < bpg {
                bm[(k2 / 8) as usize] |= 1 << (k2 % 8);
                k2 += 1;
            }
            pwrite_all(fd, bm.as_ptr(), 1024, bb as u64 * 1024);
            let mut im = [0u8; 1024];
            if gi == 0 {
                // inodes 1..10 are reserved
                im[0] = 0xFF;
                im[1] = 0x03;
            }
            pwrite_all(fd, im.as_ptr(), 1024, ib as u64 * 1024);
            // inode table: 128 zeroed blocks
            let mut t = 0u32;
            while t < itb {
                pwrite_all(fd, zeros.as_ptr(), 1024, (it as u64 + t as u64) * 1024);
                t += 1;
            }
            if gi == 0 {
                pwrite_all(fd, ino.as_ptr(), 128, it as u64 * 1024 + 128);
                pwrite_all(fd, dir.as_ptr(), 1024, root_block as u64 * 1024);
            } else {
                // backup superblock + group descriptor table at the start of the group
                let mut sbk = sb;
                put16(&mut sbk, 90, gi as u16); // s_block_group_nr
                pwrite_all(fd, sbk.as_ptr(), 1024, start as u64 * 1024);
                pwrite_all(fd, gdt.as_ptr(), 1024, (start as u64 + 1) * 1024);
            }
            gi += 1;
        }
        close(fd);
    }
    out!(
        "mkfs: ext2 on {} — {} blocks (1 KiB), {} groups, {} inodes, {} free blocks\n",
        a, blocks, ngroups, total_inodes, free_blocks
    );
    0
}

fn cmd_mkfs(arg: Option<&str>, arg2: Option<&str>) {
    let a = match arg {
        Some(a) => a,
        None => {
            out!("usage: mkfs DEVICE [ext2]   (default: FAT16; ext2 for the Linux filesystem)\n");
            return;
        }
    };
    let fstype = arg2.unwrap_or("fat16");
    if fstype == "ext2" || fstype == "ext4" {
        if format_ext2(a) == 0 {
            out!("      mount it with: mount {} /mnt ext4\n", a);
        }
    } else if format_fat16(a) == 0 {
        out!("      mount it with: mount {} /mnt\n", a);
    }
}

/// `install DISK` — copy the running ISO's kernel, initramfs and UEFI GRUB loader onto a
/// FAT16-formatted disk so the machine can boot ZikriyonOS from the disk (UEFI).
static mut BIOS_BUF: [u8; 300000] = [0; 300000];

fn cmd_install(arg: Option<&str>, arg2: Option<&str>) {
    let dev = match arg {
        Some(a) => a,
        None => {
            out!("usage: install DEVICE [part]   (writes a bootable ZikriyonOS disk; boot from the ISO first)\n");
            out!("       part = MBR partition table + ESP (FAT16) partition 1 instead of a superfloppy\n");
            return;
        }
    };
    // the source is the ISO we booted from
    let mut sr = PathBuf::from("/dev/sr0");
    let f = unsafe { openat(sr.as_ptr(), O_RDONLY, 0) };
    if f < 0 {
        out!("install: /dev/sr0 not found — boot from the ZikriyonOS ISO to install\n");
        return;
    }
    unsafe {
        close(f);
    }
    // `install DEVICE part` -> MBR partition table with one ESP (type 0xEF) at LBA 2048
    let mut partpath = PathBuf::from(dev);
    let mut use_part = false;
    if arg2 == Some("part") {
        let name = dev.trim_end_matches('/').rsplit('/').next().unwrap_or(dev);
        let mut sp = PathBuf::from("/sys/block/");
        sp.push(name);
        sp.push("/size");
        let mut sbuf = [0u8; 64];
        let total: u64 = match proc_read(sp.as_str(), &mut sbuf) {
            Some(t) => t.trim().parse().unwrap_or(0),
            None => 0,
        };
        let start_lba: u32 = 2048;
        if total <= start_lba as u64 + 8192 {
            out!("install: {} is too small for a partition table\n", dev);
            return;
        }
        let count: u32 = (total - start_lba as u64) as u32;
        let dp = PathBuf::from(dev);
        let fd = unsafe { openat(dp.as_ptr(), O_RDWR, 0) };
        if fd < 0 {
            out!("install: cannot open {}: error {}\n", dev, -fd);
            return;
        }
        let mut mbr = [0u8; 512];
        let e = 446usize;
        mbr[e] = 0x00;
        mbr[e + 1] = 0x00;
        mbr[e + 2] = 0x02;
        mbr[e + 3] = 0x00;
        mbr[e + 4] = 0xEF; // EFI System Partition (FAT16)
        mbr[e + 5] = 0xFE;
        mbr[e + 6] = 0xFF;
        mbr[e + 7] = 0xFF;
        put32(&mut mbr, e + 8, start_lba);
        put32(&mut mbr, e + 12, count);
        mbr[510] = 0x55;
        mbr[511] = 0xAA;
        unsafe {
            pwrite_all(fd, mbr.as_ptr(), 512, 0);
            ioctl(fd, 0x125F, 0); // BLKRRPART: re-read the partition table
            close(fd);
        }
        out!("install: MBR partition table written — partition 1: LBA {} + {} sectors (type 0xEF ESP)\n", start_lba, count);
        if format_fat16_at(dev, start_lba as u64 * 512, count as u64) != 0 {
            out!("install: formatting the partition failed\n");
            return;
        }
        partpath.push("1");
        use_part = true;
    } else if format_fat16(dev) != 0 {
        out!("install: formatting {} failed\n", dev);
        return;
    }
    let mnt = PathBuf::from("/mnt");
    let iso = PathBuf::from("/iso");
    unsafe {
        mkdir(iso.as_ptr(), 0o755);
    }
    let devp = if use_part { partpath } else { PathBuf::from(dev) };
    let r = unsafe { mount(devp.as_ptr(), mnt.as_ptr(), b"vfat\0".as_ptr(), 0, core::ptr::null()) };
    if r < 0 {
        out!("install: mount {} /mnt failed: error {}\n", devp.as_str(), -r);
        return;
    }
    // iso9660 is read-only: mount it with MS_RDONLY (1), otherwise the kernel tries a
    // read-write open of /dev/sr0 and fails with EROFS ("Can't open blockdev").
    let r = unsafe {
        mount(
            b"/dev/sr0\0".as_ptr(),
            iso.as_ptr(),
            b"iso9660\0".as_ptr(),
            1,
            core::ptr::null(),
        )
    };
    if r < 0 {
        out!("install: mount /dev/sr0 /iso failed: error {}\n", -r);
        unsafe {
            umount2(mnt.as_ptr(), 0);
        }
        return;
    }
    for d in [b"/mnt/boot\0".as_ptr(), b"/mnt/boot/grub\0".as_ptr(), b"/mnt/EFI\0".as_ptr(), b"/mnt/EFI/BOOT\0".as_ptr()] {
        unsafe {
            mkdir(d, 0o755);
        }
    }
    let pairs: [(&str, &str); 4] = [
        ("/iso/boot/bzImage", "/mnt/boot/bzImage"),
        ("/iso/boot/initramfs.cpio.gz", "/mnt/boot/initramfs.cpio.gz"),
        ("/iso/EFI/BOOT/BOOTX64.EFI", "/mnt/EFI/BOOT/BOOTX64.EFI"),
        ("/iso/boot/grub/grub.cfg", "/mnt/boot/grub/grub.cfg"),
    ];
    let mut ok = 0;
    for (s, d) in pairs {
        let n = copy_one(s, d);
        if n < 0 {
            out!("install: copy {} -> {} failed: error {}\n", s, d, -n);
        } else {
            out!("  copied {} -> {} ({} bytes)\n", s, d, n);
            ok += 1;
        }
    }
    // BIOS disk boot: boot.img code (446 bytes) into the MBR, core.img at LBA 1
    if use_part {
        let bn = unsafe { read_file("/iso/boot/grub/bios/boot.img", &mut BIOS_BUF[..4096]) };
        let cn = unsafe { read_file("/iso/boot/grub/bios/core.img", &mut BIOS_BUF[4096..]) };
        if bn >= 512 && cn > 0 {
            let dp2 = PathBuf::from(dev);
            let dfd = unsafe { openat(dp2.as_ptr(), O_RDWR, 0) };
            if dfd >= 0 {
                unsafe {
                    pwrite_all(dfd, BIOS_BUF.as_ptr(), 446, 0);
                    pwrite_all(dfd, BIOS_BUF.as_ptr().add(4096), cn as usize, 512);
                    close(dfd);
                }
                out!("install: BIOS boot code + core.img written (core {} bytes at LBA 1)\n", cn);
            }
        } else {
            out!("install: BIOS boot images not found in the ISO (/boot/grub/bios) — BIOS disk boot skipped\n");
        }
    }
    unsafe {
        sync();
        umount2(iso.as_ptr(), 0);
        umount2(mnt.as_ptr(), 0);
    }
    if ok == 4 {
        out!("install: done — {} is bootable (UEFI): /EFI/BOOT/BOOTX64.EFI + /boot/bzImage + /boot/initramfs.cpio.gz\n", dev);
        out!("         set the VM to boot from this disk with EFI enabled.\n");
    } else {
        out!("install: incomplete ({} of 3 files copied)\n", ok);
    }
}

// ---------- mount / umount with arguments ----------

fn cmd_mount_op(dev: Option<&str>, dir: Option<&str>, fst: Option<&str>) {
    let (d, m) = match (dev, dir) {
        (Some(d), Some(m)) => (d, m),
        _ => {
            out!("usage: mount DEV DIR [fstype]   (default vfat)\n");
            return;
        }
    };
    let pd = PathBuf::from(d);
    let pm = resolve(m);
    let fstype = fst.unwrap_or("vfat");
    let mut fb = [0u8; 16];
    let b = fstype.as_bytes();
    let mut i = 0;
    while i < b.len() && i < 15 {
        fb[i] = b[i];
        i += 1;
    }
    fb[i] = 0;
    let r = unsafe { mount(pd.as_ptr(), pm.as_ptr(), fb.as_ptr(), 0, core::ptr::null()) };
    if r < 0 {
        out!("mount: {} on {} failed: error {}\n", d, m, -r);
    } else {
        out!("mounted {} on {} ({})\n", d, m, fstype);
    }
}

fn cmd_umount(arg: Option<&str>) {
    let a = match arg {
        Some(a) => a,
        None => {
            out!("usage: umount DIR\n");
            return;
        }
    };
    let p = resolve(a);
    let r = unsafe { umount2(p.as_ptr(), 0) };
    if r < 0 {
        out!("umount: {}: error {}\n", a, -r);
    } else {
        out!("unmounted {}\n", a);
    }
}

fn cmd_mount() {
    let mut buf = [0u8; 8192];
    let n = read_file("/proc/mounts", &mut buf);
    if n < 0 {
        out!("mount: cannot read /proc/mounts: error {}\n", -n);
        return;
    }
    if n == 0 {
        out!("mount: /proc/mounts is empty\n");
        return;
    }
    out!("DEVICE           MOUNTPOINT         FSTYPE     OPTIONS\n");
    for line in core::str::from_utf8(&buf[..n as usize]).unwrap_or("").lines() {
        let mut it = line.split_whitespace();
        let dev = it.next().unwrap_or("-");
        let mnt = it.next().unwrap_or("-");
        let fst = it.next().unwrap_or("-");
        let opt = it.next().unwrap_or("");
        out!("{:<16} {:<18} {:<10} {}\n", dev, mnt, fst, opt);
    }
}

fn cmd_free() {
    let mut buf = [0u8; 4096];
    let n = read_file("/proc/meminfo", &mut buf);
    if n < 0 {
        out!("free: cannot read /proc/meminfo: error {}\n", -n);
        return;
    }
    let text = core::str::from_utf8(&buf[..n as usize]).unwrap_or("");
    let total = meminfo_value(text, "MemTotal:").unwrap_or(0);
    let free = meminfo_value(text, "MemFree:").unwrap_or(0);
    let avail = meminfo_value(text, "MemAvailable:").unwrap_or(0);
    let used = if total > avail { total - avail } else { 0 };
    out!("              total        used        free   available\n");
    out!("Mem:      {:>9} kB {:>9} kB {:>9} kB {:>9} kB\n", total, used, free, avail);
    out!("Mem:      {:>7} MiB {:>8} MiB {:>8} MiB {:>8} MiB\n", total / 1024, used / 1024, free / 1024, avail / 1024);
}

static mut KLOG: [u8; 65536] = [0; 65536];

fn cmd_dmesg() {
    unsafe {
        let size = klog_read(core::ptr::null_mut(), 0, SYSLOG_ACTION_SIZE_BUFFER);
        let mut cap = KLOG.len();
        if size > 0 && (size as usize) < cap {
            cap = size as usize;
        }
        let n = klog_read(KLOG.as_mut_ptr(), cap, SYSLOG_ACTION_READ_ALL);
        if n < 0 {
            out!("dmesg: cannot read kernel ring buffer: error {}\n", -n);
            return;
        }
        let data = &KLOG[..n as usize];
        write_all(data);
        if n == 0 || data[data.len() - 1] != b'\n' {
            put("\n");
        }
    }
}

fn is_numeric(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|c| c.is_ascii_digit())
}


/// Print one block device (name, size in MiB) from /sys/block/<name>/size.
fn lsblk_print(name: &str, dir: &str) {
    let mut p = PathBuf::from(dir);
    p.push("/size");
    let mut sbuf = [0u8; 64];
    let sectors: u64 = match proc_read(p.as_str(), &mut sbuf) {
        Some(s) => s.trim().parse().unwrap_or(0),
        None => 0,
    };
    let bytes = sectors.saturating_mul(512);
    if bytes >= 1024 * 1024 * 1024 {
        out!("{:<14} {:>7} GiB  disk\n", name, bytes / (1024 * 1024 * 1024));
    } else {
        out!("{:<14} {:>7} MiB  disk\n", name, bytes / (1024 * 1024));
    }
}

fn cmd_lsblk() {
    let fd = unsafe { openat(b"/sys/block\0".as_ptr(), O_RDONLY | O_DIRECTORY, 0) };
    if fd < 0 {
        // fall back to /proc/partitions when /sys is not mounted
        let mut buf = [0u8; 2048];
        let n = read_file("/proc/partitions", &mut buf);
        if n <= 0 {
            out!("lsblk: cannot read /sys/block or /proc/partitions: error {}\n", -fd);
            return;
        }
        out!("{}\n", core::str::from_utf8(&buf[..n as usize]).unwrap_or(""));
        return;
    }
    out!("NAME              SIZE  TYPE\n");
    let mut buf = [0u8; 4096];
    let mut found = 0usize;
    loop {
        let n = unsafe { getdents64(fd, buf.as_mut_ptr(), buf.len()) };
        if n <= 0 {
            break;
        }
        let mut off = 0usize;
        while off < n as usize {
            let reclen = u16::from_le_bytes([buf[off + 16], buf[off + 17]]) as usize;
            let name_bytes = &buf[off + 19..off + reclen];
            let mut nl = 0;
            while nl < name_bytes.len() && name_bytes[nl] != 0 {
                nl += 1;
            }
            if let Ok(name) = core::str::from_utf8(&name_bytes[..nl]) {
                if name != "." && name != ".." {
                    let mut dir = PathBuf::from("/sys/block/");
                    dir.push(name);
                    lsblk_print(name, dir.as_str());
                    found += 1;
                    // partitions: /sys/block/<dev>/<dev>N
                    let dfd = unsafe { openat(dir.as_ptr(), O_RDONLY | O_DIRECTORY, 0) };
                    if dfd >= 0 {
                        let mut pbuf = [0u8; 4096];
                        loop {
                            let pn = unsafe { getdents64(dfd, pbuf.as_mut_ptr(), pbuf.len()) };
                            if pn <= 0 {
                                break;
                            }
                            let mut poff = 0usize;
                            while poff < pn as usize {
                                let preclen = u16::from_le_bytes([pbuf[poff + 16], pbuf[poff + 17]]) as usize;
                                let pname_b = &pbuf[poff + 19..poff + preclen];
                                let mut pnl = 0;
                                while pnl < pname_b.len() && pname_b[pnl] != 0 {
                                    pnl += 1;
                                }
                                if let Ok(pname) = core::str::from_utf8(&pname_b[..pnl]) {
                                    if pname.starts_with(name) && pname.len() > name.len()
                                        && pname.as_bytes()[name.len()].is_ascii_digit()
                                    {
                                        let mut pdir = PathBuf::from("/sys/block/");
                                        pdir.push(name);
                                        pdir.push("/");
                                        pdir.push(pname);
                                        let mut psb = [0u8; 64];
                                        let mut sp = PathBuf::from("/sys/block/");
                                        sp.push(name);
                                        sp.push("/");
                                        sp.push(pname);
                                        sp.push("/size");
                                        let secs: u64 = proc_read(sp.as_str(), &mut psb)
                                            .and_then(|v| v.trim().parse().ok())
                                            .unwrap_or(0);
                                        out!("{:<14} {:>7} MiB  part\n", pname, secs.saturating_mul(512) / (1024 * 1024));
                                    }
                                }
                                poff += preclen;
                            }
                        }
                        unsafe {
                            close(dfd);
                        }
                    }
                }
            }
            off += reclen;
        }
    }
    unsafe {
        close(fd);
    }
    if found == 0 {
        out!("lsblk: no block devices found\n");
    }
}

fn cmd_uptime() {
    let mut buf = [0u8; 256];
    match proc_read("/proc/uptime", &mut buf) {
        Some(t) => {
            let mut it = t.split_whitespace();
            let up: f64 = it.next().unwrap_or("0").parse().unwrap_or(0.0);
            let idle: f64 = it.next().unwrap_or("0").parse().unwrap_or(0.0);
            let total = up as u64;
            let d = total / 86400;
            let h = (total % 86400) / 3600;
            let m = (total % 3600) / 60;
            let s = total % 60;
            out!("up {} day{}, {:02}:{:02}:{:02}   idle {}s\n", d, if d == 1 { "" } else { "s" }, h, m, s, idle as u64);
        }
        None => out!("uptime: cannot read /proc/uptime\n"),
    }
}

/// Days since 1970-01-01 -> (year, month, day); Howard Hinnant's civil_from_days.
pub fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = (z - era * 146097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

fn cmd_date() {
    let t = unsafe { realtime_secs() };
    let days = t.div_euclid(86400);
    let secs = t.rem_euclid(86400);
    let (y, mo, d) = civil_from_days(days);
    let hh = secs / 3600;
    let mm = (secs % 3600) / 60;
    let ss = secs % 60;
    out!("{:04}-{:02}-{:02} {:02}:{:02}:{:02} UTC\n", y, mo, d, hh, mm, ss);
}


fn days_from_civil(y: i64, m: u32, d: u32) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = (y - era * 400) as u64;
    let mp = if m > 2 { m - 3 } else { m + 9 } as u64;
    let doy = (153 * mp + 2) / 5 + d as u64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe as i64 - 719468
}

/// `date -s EPOCH` — set the system clock (needs CAP_SYS_TIME, PID 1 has it).
fn cmd_date_set(epoch: &str) {
    let t: i64 = match epoch.parse() {
        Ok(v) => v,
        Err(_) => {
            out!("date: invalid epoch '{}'\n", epoch);
            return;
        }
    };
    let r = unsafe { set_realtime_secs(t) };
    if r < 0 {
        out!("date: clock_settime failed: error {}\n", -r);
    } else {
        out!("date: system clock set to {} (epoch {})\n", t, t);
    }
}

/// `hwclock` — read the RTC from /proc/driver/rtc; `hwclock -s` copies it into the
/// system clock (clock_settime).
fn cmd_hwclock(arg: Option<&str>) {
    let mut buf = [0u8; 1024];
    let n = read_file("/proc/driver/rtc", &mut buf);
    if n <= 0 {
        out!("hwclock: cannot read /proc/driver/rtc (error {})\n", -n);
        return;
    }
    let text = core::str::from_utf8(&buf[..n as usize]).unwrap_or("");
    let mut date_s = "";
    let mut time_s = "";
    for line in text.lines() {
        if let Some(v) = line.strip_prefix("rtc_date") {
            date_s = v.trim_start_matches(|c: char| c == ':' || c == ' ' || c == '\t');
        } else if let Some(v) = line.strip_prefix("rtc_time") {
            time_s = v.trim_start_matches(|c: char| c == ':' || c == ' ' || c == '\t');
        }
    }
    let date_s = date_s.trim();
    let time_s = time_s.trim();
    if date_s.is_empty() || time_s.is_empty() {
        out!("hwclock: unexpected /proc/driver/rtc format\n");
        return;
    }
    out!("RTC: {} {}\n", date_s, time_s);
    if arg == Some("-s") || arg == Some("--hctosys") {
        // parse YYYY-MM-DD and HH:MM:SS
        let mut dp = date_s.split('-');
        let y: i64 = dp.next().unwrap_or("0").parse().unwrap_or(0);
        let mo: u32 = dp.next().unwrap_or("0").parse().unwrap_or(0);
        let d: u32 = dp.next().unwrap_or("0").parse().unwrap_or(0);
        let mut tp = time_s.split(':');
        let hh: i64 = tp.next().unwrap_or("0").parse().unwrap_or(0);
        let mm: i64 = tp.next().unwrap_or("0").parse().unwrap_or(0);
        let ss: i64 = tp.next().unwrap_or("0").parse().unwrap_or(0);
        if y < 1970 || mo == 0 || d == 0 {
            out!("hwclock: invalid RTC date\n");
            return;
        }
        let epoch = days_from_civil(y, mo, d) * 86400 + hh * 3600 + mm * 60 + ss;
        let r = unsafe { set_realtime_secs(epoch) };
        if r < 0 {
            out!("hwclock: clock_settime failed: error {}\n", -r);
        } else {
            out!("hwclock: system clock set from RTC (epoch {})\n", epoch);
        }
    }
}

static mut TEXT_BUF: [u8; 65536] = [0; 65536];

/// Read a text file into TEXT_BUF, returning its length (or negative errno).
fn read_text_file(path: &str) -> isize {
    unsafe { read_file(path, &mut TEXT_BUF) }
}

fn text_str(n: isize) -> &'static str {
    if n <= 0 {
        return "";
    }
    core::str::from_utf8(unsafe { &TEXT_BUF[..n as usize] }).unwrap_or("")
}

fn cmd_head(arg: Option<&str>, arg2: Option<&str>, arg3: Option<&str>) {
    let (count, file) = if arg == Some("-n") {
        (arg2.unwrap_or("10").parse().unwrap_or(10), arg3)
    } else {
        (10usize, arg)
    };
    let f = match file {
        Some(f) => f,
        None => {
            out!("usage: head [-n N] FILE\n");
            return;
        }
    };
    let p = resolve(f);
    let n = read_text_file(p.as_str());
    if n < 0 {
        out!("head: {}: error {}\n", f, -n);
        return;
    }
    for (i, line) in text_str(n).lines().enumerate() {
        if i >= count {
            break;
        }
        out!("{}\n", line);
    }
}

fn cmd_tail(arg: Option<&str>, arg2: Option<&str>, arg3: Option<&str>) {
    let (count, file) = if arg == Some("-n") {
        (arg2.unwrap_or("10").parse().unwrap_or(10), arg3)
    } else {
        (10usize, arg)
    };
    let f = match file {
        Some(f) => f,
        None => {
            out!("usage: tail [-n N] FILE\n");
            return;
        }
    };
    let p = resolve(f);
    let n = read_text_file(p.as_str());
    if n < 0 {
        out!("tail: {}: error {}\n", f, -n);
        return;
    }
    let t = text_str(n);
    let lines: usize = t.lines().count();
    let start = if lines > count { lines - count } else { 0 };
    for (i, line) in t.lines().enumerate() {
        if i >= start {
            out!("{}\n", line);
        }
    }
}

fn cmd_wc(arg: Option<&str>) {
    let f = match arg {
        Some(f) => f,
        None => {
            out!("usage: wc FILE\n");
            return;
        }
    };
    let p = resolve(f);
    let n = read_text_file(p.as_str());
    if n < 0 {
        out!("wc: {}: error {}\n", f, -n);
        return;
    }
    let t = text_str(n);
    let lines = t.lines().count();
    let words = t.split_whitespace().count();
    out!("{} {} {} {}\n", lines, words, n, f);
}

fn cmd_grep(arg: Option<&str>, arg2: Option<&str>) {
    let (pat, f) = match (arg, arg2) {
        (Some(p), Some(f)) => (p, f),
        _ => {
            out!("usage: grep PATTERN FILE\n");
            return;
        }
    };
    let p = resolve(f);
    let n = read_text_file(p.as_str());
    if n < 0 {
        out!("grep: {}: error {}\n", f, -n);
        return;
    }
    let mut hits = 0usize;
    for (i, line) in text_str(n).lines().enumerate() {
        if line.contains(pat) {
            out!("{}: {}\n", i + 1, line);
            hits += 1;
        }
    }
    if hits == 0 {
        out!("grep: no match\n");
        set_status(1);
    }
}

fn cmd_sleep(arg: Option<&str>) {
    let n: u64 = match arg {
        Some(a) => a.parse().unwrap_or(0),
        None => 0,
    };
    if n == 0 {
        out!("usage: sleep SECONDS\n");
        return;
    }
    let mut left = n;
    while left > 0 {
        unsafe {
            sleep_ms(1000);
        }
        left -= 1;
    }
}

fn cmd_ps() {
    let fd = unsafe { openat(b"/proc\0".as_ptr(), O_RDONLY | O_DIRECTORY, 0) };
    if fd < 0 {
        out!("ps: cannot open /proc: error {}\n", -fd);
        return;
    }
    let mut buf = [0u8; 4096];
    let mut count = 0usize;
    out!("  PID  COMMAND\n");
    loop {
        let n = unsafe { getdents64(fd, buf.as_mut_ptr(), buf.len()) };
        if n <= 0 {
            break;
        }
        let mut off = 0usize;
        while off < n as usize {
            let reclen = u16::from_le_bytes([buf[off + 16], buf[off + 17]]) as usize;
            let name_bytes = &buf[off + 19..off + reclen];
            let mut nl = 0;
            while nl < name_bytes.len() && name_bytes[nl] != 0 {
                nl += 1;
            }
            if let Ok(name) = core::str::from_utf8(&name_bytes[..nl]) {
                if is_numeric(name) {
                    let mut path = PathBuf::from("/proc/");
                    path.push(name);
                    path.push("/comm");
                    let mut cbuf = [0u8; 128];
                    let comm = proc_read(path.as_str(), &mut cbuf).unwrap_or("?");
                    out!("{:>5}  {}\n", name, comm);
                    count += 1;
                }
            }
            off += reclen;
        }
    }
    unsafe {
        close(fd);
    }
    if count == 0 {
        out!("ps: no processes found\n");
    }
}


// ---------- v1.7.0: stat / ls -l ----------

/// Format a mode into "drwxr-xr-x" (10 chars).
fn mode_string(mode: u32) -> [u8; 10] {
    let mut out = [b'-'; 10];
    out[0] = match mode & 0o170000 {
        0o040000 => b'd',
        0o120000 => b'l',
        0o020000 => b'c',
        0o060000 => b'b',
        0o010000 => b'p',
        0o140000 => b's',
        _ => b'-',
    };
    let perms = [0o400u32, 0o200, 0o100, 0o040, 0o020, 0o010, 0o004, 0o002, 0o001];
    let chars = [b'r', b'w', b'x', b'r', b'w', b'x', b'r', b'w', b'x'];
    let mut i = 0;
    while i < 9 {
        if mode & perms[i] != 0 {
            out[1 + i] = chars[i];
        }
        i += 1;
    }
    out
}

fn rd64(b: &[u8], off: usize) -> u64 {
    u64::from_le_bytes([
        b[off], b[off + 1], b[off + 2], b[off + 3], b[off + 4], b[off + 5], b[off + 6], b[off + 7],
    ])
}

fn rd32(b: &[u8], off: usize) -> u32 {
    u32::from_le_bytes([b[off], b[off + 1], b[off + 2], b[off + 3]])
}

/// `ls -l` — mode, size and name for each entry of DIR.
fn ls_long(dir: &PathBuf) {
    let fd = unsafe { openat(dir.as_ptr(), O_RDONLY | O_DIRECTORY, 0) };
    if fd < 0 {
        out!("ls: cannot open '{}': error {}\n", dir.as_str(), -fd);
        return;
    }
    let mut buf = [0u8; 4096];
    loop {
        let n = unsafe { getdents64(fd, buf.as_mut_ptr(), buf.len()) };
        if n <= 0 {
            break;
        }
        let mut off = 0usize;
        while off < n as usize {
            let reclen = u16::from_le_bytes([buf[off + 16], buf[off + 17]]) as usize;
            let name_b = &buf[off + 19..off + reclen];
            let mut nl = 0;
            while nl < name_b.len() && name_b[nl] != 0 {
                nl += 1;
            }
            if let Ok(name) = core::str::from_utf8(&name_b[..nl]) {
                if name != "." && name != ".." {
                    let mut full = PathBuf::from(dir.as_str());
                    if dir.as_str() != "/" {
                        full.push("/");
                    }
                    full.push(name);
                    let mut st = [0u8; 144];
                    let r = unsafe { fstatat(full.as_ptr(), st.as_mut_ptr()) };
                    if r < 0 {
                        out!("?--------- {:>10} {}\n", 0, name);
                    } else {
                        let mode = rd32(&st, 24);
                        let size = rd64(&st, 48);
                        let ms = mode_string(mode);
                        let ms_str = core::str::from_utf8(&ms).unwrap_or("----------");
                        out!("{} {:>10} {}\n", ms_str, size, name);
                    }
                }
            }
            off += reclen;
        }
    }
    unsafe {
        close(fd);
    }
}

fn cmd_stat(arg: Option<&str>) {
    let a = match arg {
        Some(a) => a,
        None => {
            out!("usage: stat FILE\n");
            return;
        }
    };
    let p = resolve(a);
    let mut st = [0u8; 144];
    let r = unsafe { fstatat(p.as_ptr(), st.as_mut_ptr()) };
    if r < 0 {
        out!("stat: {}: error {}\n", a, -r);
        return;
    }
    let mode = rd32(&st, 24);
    let size = rd64(&st, 48);
    let ino = rd64(&st, 8);
    let nlink = rd64(&st, 16);
    let uid = rd32(&st, 28);
    let gid = rd32(&st, 32);
    let mtime = rd64(&st, 88) as i64;
    let ms = mode_string(mode);
    let ms_str = core::str::from_utf8(&ms).unwrap_or("----------");
    out!("  File: {}\n", a);
    out!("  Size: {}\n", size);
    out!("  Mode: {} ({:o})\n", ms_str, mode);
    out!(" Links: {}   Inode: {}\n", nlink, ino);
    out!("   Uid: {}   Gid: {}\n", uid, gid);
    let days = mtime.div_euclid(86400);
    let secs = mtime.rem_euclid(86400);
    let (y, mo, d) = civil_from_days(days);
    out!(
        "Modify: {:04}-{:02}-{:02} {:02}:{:02}:{:02} UTC\n",
        y, mo, d, secs / 3600, (secs % 3600) / 60, secs % 60
    );
}

// ---------- v1.16.0: ls -R, find, edit ----------

/// Recursive listing (ls -R): prints each directory then its entries, then recurses.
fn ls_recursive(dir: &PathBuf, depth: usize) {
    if depth > 8 {
        return;
    }
    let fd = unsafe { openat(dir.as_ptr(), O_RDONLY | O_DIRECTORY, 0) };
    if fd < 0 {
        out!("ls: cannot open '{}': error {}\n", dir.as_str(), -fd);
        return;
    }
    out!("\n{}:\n", dir.as_str());
    let mut buf = [0u8; 4096];
    loop {
        let n = unsafe { getdents64(fd, buf.as_mut_ptr(), buf.len()) };
        if n <= 0 {
            break;
        }
        let mut off = 0usize;
        while off < n as usize {
            let reclen = u16::from_le_bytes([buf[off + 16], buf[off + 17]]) as usize;
            let dtype = buf[off + 18];
            let name_ptr = &buf[off + 19..off + reclen];
            let mut nl = 0;
            while nl < name_ptr.len() && name_ptr[nl] != 0 {
                nl += 1;
            }
            if let Ok(name) = core::str::from_utf8(&name_ptr[..nl]) {
                if name != "." && name != ".." {
                    if dtype == 4 {
                        out!("{}/  ", name);
                    } else {
                        out!("{}  ", name);
                    }
                }
            }
            off += reclen;
        }
    }
    out!("\n");
    unsafe {
        close(fd);
    }
    // second pass: recurse into subdirectories
    let fd = unsafe { openat(dir.as_ptr(), O_RDONLY | O_DIRECTORY, 0) };
    if fd < 0 {
        return;
    }
    loop {
        let n = unsafe { getdents64(fd, buf.as_mut_ptr(), buf.len()) };
        if n <= 0 {
            break;
        }
        let mut off = 0usize;
        while off < n as usize {
            let reclen = u16::from_le_bytes([buf[off + 16], buf[off + 17]]) as usize;
            let dtype = buf[off + 18];
            let name_ptr = &buf[off + 19..off + reclen];
            let mut nl = 0;
            while nl < name_ptr.len() && name_ptr[nl] != 0 {
                nl += 1;
            }
            if dtype == 4 {
                if let Ok(name) = core::str::from_utf8(&name_ptr[..nl]) {
                    if name != "." && name != ".." {
                        let mut sub = PathBuf::from(dir.as_str());
                        if dir.as_str() != "/" {
                            sub.push("/");
                        }
                        sub.push(name);
                        ls_recursive(&sub, depth + 1);
                    }
                }
            }
            off += reclen;
        }
    }
    unsafe {
        close(fd);
    }
}

/// `find PATTERN [DIR]` — recursive name match (glob * and ?), prints full paths.
fn find_rec(dir: &PathBuf, pat: &str, depth: usize) {
    if depth > 8 {
        return;
    }
    let fd = unsafe { openat(dir.as_ptr(), O_RDONLY | O_DIRECTORY, 0) };
    if fd < 0 {
        return;
    }
    let mut buf = [0u8; 4096];
    loop {
        let n = unsafe { getdents64(fd, buf.as_mut_ptr(), buf.len()) };
        if n <= 0 {
            break;
        }
        let mut off = 0usize;
        while off < n as usize {
            let reclen = u16::from_le_bytes([buf[off + 16], buf[off + 17]]) as usize;
            let dtype = buf[off + 18];
            let name_ptr = &buf[off + 19..off + reclen];
            let mut nl = 0;
            while nl < name_ptr.len() && name_ptr[nl] != 0 {
                nl += 1;
            }
            if let Ok(name) = core::str::from_utf8(&name_ptr[..nl]) {
                if name != "." && name != ".." {
                    let mut full = PathBuf::from(dir.as_str());
                    if dir.as_str() != "/" {
                        full.push("/");
                    }
                    full.push(name);
                    if glob_match(pat.as_bytes(), name.as_bytes()) {
                        if dtype == 4 {
                            out!("{}/\n", full.as_str());
                        } else {
                            out!("{}\n", full.as_str());
                        }
                    }
                    if dtype == 4 {
                        find_rec(&full, pat, depth + 1);
                    }
                }
            }
            off += reclen;
        }
    }
    unsafe {
        close(fd);
    }
}

fn cmd_find(pat: Option<&str>, dir: Option<&str>) {
    let pat = match pat {
        Some(p) => p,
        None => {
            out!("usage: find PATTERN [DIR]   (glob: * and ?)\n");
            return;
        }
    };
    let d = match dir {
        Some(a) => resolve(a),
        None => PathBuf::from("."),
    };
    find_rec(&d, pat, 0);
}

static mut EDIT_BUF: [u8; 8192] = [0; 8192];

/// `edit FILE` — a tiny line editor: type lines (appended), '.' saves and quits,
/// ':q' quits without saving, ':p' prints, ':w' writes.
fn cmd_edit(arg: Option<&str>) {
    let f = match arg {
        Some(a) => a,
        None => {
            out!("usage: edit FILE\n");
            return;
        }
    };
    let p = resolve(f);
    let n = unsafe { read_file(p.as_str(), &mut EDIT_BUF) };
    let mut len: usize = if n > 0 { n as usize } else { 0 };
    out!("edit: {} ({} bytes)\n", f, len);
    out!("type lines; '.' saves and quits, :q quits, :w writes, :p prints\n");
    if len > 0 {
        if let Ok(t) = core::str::from_utf8(unsafe { &EDIT_BUF[..len] }) {
            out!("{}\n", t);
        }
    }
    loop {
        put("edit> ");
        let mut line = [0u8; 256];
        match read_line(&mut line) {
            Some(k) => {
                let s = match core::str::from_utf8(&line[..k]) {
                    Ok(v) => v,
                    Err(_) => "",
                };
                let t = s.trim_end();
                if t == "." {
                    break;
                }
                if t == ":q" || t == ":q!" {
                    out!("edit: quit without saving\n");
                    return;
                }
                if t == ":p" {
                    if let Ok(x) = core::str::from_utf8(unsafe { &EDIT_BUF[..len] }) {
                        out!("{}\n", x);
                    }
                    continue;
                }
                if t == ":w" {
                    write_edit_file(&p, len);
                    continue;
                }
                let sb = s.as_bytes();
                unsafe {
                    if len + sb.len() + 1 < EDIT_BUF.len() {
                        EDIT_BUF[len..len + sb.len()].copy_from_slice(sb);
                        len += sb.len();
                        EDIT_BUF[len] = b'\n';
                        len += 1;
                    }
                }
            }
            None => break,
        }
    }
    write_edit_file(&p, len);
}

fn write_edit_file(p: &PathBuf, len: usize) {
    let fd = unsafe { openat(p.as_ptr(), O_WRONLY | O_CREAT | O_TRUNC, 0o644) };
    if fd < 0 {
        out!("edit: cannot write {}: error {}\n", p.as_str(), -fd);
        return;
    }
    let mut off = 0usize;
    let data = unsafe { &EDIT_BUF[..len] };
    while off < len {
        let w = unsafe { write(fd, data.as_ptr().add(off), len - off) };
        if w <= 0 {
            break;
        }
        off += w as usize;
    }
    unsafe {
        close(fd);
    }
    out!("edit: wrote {} bytes to {}\n", len, p.as_str());
}

fn cmd_ls(arg: Option<&str>, arg2: Option<&str>) {
    if arg == Some("-R") || arg == Some("-rR") {
        let d = match arg2 {
            Some(a) => resolve(a),
            None => PathBuf::from("."),
        };
        ls_recursive(&d, 0);
        return;
    }
    if arg == Some("-l") || arg == Some("-la") || arg == Some("-al") {
        let d = match arg2 {
            Some(a) => resolve(a),
            None => PathBuf::from("."),
        };
        ls_long(&d);
        return;
    }
    if let Some(a) = arg {
        if has_glob(a) {
            let (dir, pat) = split_glob(a);
            let mut any = false;
            glob_each(&dir, pat, |name| {
                out!("{}  ", name);
                any = true;
            });
            if any {
                out!("\n");
            }
            return;
        }
    }
    let p = match arg {
        Some(a) => resolve(a),
        None => PathBuf::from("."),
    };
    let fd = unsafe { openat(p.as_ptr(), O_RDONLY | O_DIRECTORY, 0) };
    if fd < 0 {
        out!("ls: cannot open '{}': error {}\n", p.as_str(), -fd);
        return;
    }
    let mut buf = [0u8; 4096];
    loop {
        let n = unsafe { getdents64(fd, buf.as_mut_ptr(), buf.len()) };
        if n <= 0 {
            break;
        }
        let mut off = 0usize;
        while off < n as usize {
            let reclen = u16::from_le_bytes([buf[off + 16], buf[off + 17]]) as usize;
            let dtype = buf[off + 18];
            let name_ptr = &buf[off + 19..off + reclen];
            let mut nl = 0;
            while nl < name_ptr.len() && name_ptr[nl] != 0 {
                nl += 1;
            }
            if let Ok(name) = core::str::from_utf8(&name_ptr[..nl]) {
                if name != "." && name != ".." {
                    // 4 = DT_DIR
                    if dtype == 4 {
                        out!("{}/  ", name);
                    } else {
                        out!("{}  ", name);
                    }
                }
            }
            off += reclen;
        }
    }
    out!("\n");
    unsafe {
        close(fd);
    }
}

fn cmd_cat(arg: Option<&str>) {
    let a = match arg {
        Some(a) => a,
        None => {
            out!("cat: missing file operand\n");
            return;
        }
    };
    let p = resolve(a);
    let fd = unsafe { openat(p.as_ptr(), O_RDONLY, 0) };
    if fd < 0 {
        out!("cat: {}: error {}\n", a, -fd);
        set_status(1);
        return;
    }
    let mut buf = [0u8; 2048];
    loop {
        let n = unsafe { read(fd, buf.as_mut_ptr(), buf.len()) };
        if n <= 0 {
            break;
        }
        write_all(&buf[..n as usize]);
    }
    unsafe {
        close(fd);
    }
}

fn cmd_pwd() {
    let mut buf = [0u8; 512];
    let r = unsafe { getcwd(buf.as_mut_ptr(), buf.len()) };
    if r > 0 {
        out!("{}\n", cwd_str(&buf));
    } else {
        out!("pwd: error {}\n", -r);
    }
}

fn cmd_cd(arg: Option<&str>) {
    let target = arg.unwrap_or("/");
    let p = resolve(target);
    let r = unsafe { chdir(p.as_ptr()) };
    if r < 0 {
        out!("cd: {}: error {}\n", target, -r);
    }
}

fn cmd_mkdir(arg: Option<&str>, arg2: Option<&str>) {
    let (parents, a) = if arg == Some("-p") {
        (true, arg2)
    } else {
        (false, arg)
    };
    let a = match a {
        Some(a) => a,
        None => {
            out!("usage: mkdir [-p] DIR\n");
            return;
        }
    };
    if parents {
        // create every prefix of the path ("/mnt/a/b/c")
        let mut cur = PathBuf::new();
        for (i, part) in a.split('/').enumerate() {
            if i == 0 && a.starts_with('/') {
                cur.push("/");
                continue;
            }
            if part.is_empty() {
                continue;
            }
            cur.push(part);
            cur.push("/");
            let mut d = PathBuf::new();
            let s = cur.as_str();
            d.push(s.trim_end_matches('/'));
            if d.len == 0 {
                continue;
            }
            unsafe {
                mkdir(d.as_ptr(), 0o755);
            }
        }
        return;
    }
    let p = resolve(a);
    let r = unsafe { mkdir(p.as_ptr(), 0o755) };
    if r < 0 {
        out!("mkdir: {}: error {}\n", a, -r);
        set_status(1);
    }
}

fn cmd_rm(arg: Option<&str>, arg2: Option<&str>) {
    let (recursive, a) = if arg == Some("-r") || arg == Some("-R") {
        (true, arg2)
    } else {
        (false, arg)
    };
    let a = match a {
        Some(a) => a,
        None => {
            out!("usage: rm [-r] PATH\n");
            return;
        }
    };
    if has_glob(a) {
        let (dir, pat) = split_glob(a);
        let mut hits = 0usize;
        let mut names: [u8; 1024] = [0; 1024];
        let mut used = 0usize;
        glob_each(&dir, pat, |name| {
            // copy the name so we can rebuild the path afterwards
            for &c in name.as_bytes() {
                if used < names.len() - 1 {
                    names[used] = c;
                    used += 1;
                }
            }
            names[used] = b'\n';
            used += 1;
            hits += 1;
        });
        if hits == 0 {
            out!("rm: no match\n");
            return;
        }
        // delete each matched name (names are newline separated)
        let mut start = 0usize;
        for i in 0..used {
            if names[i] == b'\n' {
                if let Ok(name) = core::str::from_utf8(&names[start..i]) {
                    let mut full = PathBuf::from(dir.as_str());
                    if dir.as_str() != "/" {
                        full.push("/");
                    }
                    full.push(name);
                    if recursive {
                        remove_tree(full.as_str());
                    } else {
                        let mut r = unsafe { unlink(full.as_ptr()) };
                        if r < 0 {
                            r = unsafe { rmdir(full.as_ptr()) };
                        }
                        if r < 0 {
                            out!("rm: {}: error {}\n", name, -r);
                        }
                    }
                }
                start = i + 1;
            }
        }
        return;
    }
    if recursive {
        let p = resolve(a);
        remove_tree(p.as_str());
        return;
    }
    let p = resolve(a);
    let mut r = unsafe { unlink(p.as_ptr()) };
    if r < 0 {
        r = unsafe { rmdir(p.as_ptr()) };
    }
    if r < 0 {
        out!("rm: {}: error {}\n", a, -r);
        set_status(1);
    }
}


// ---------- v1.6.0: glob, recursive remove, df, chmod, sync ----------

/// Simple glob matcher: '*' = any run of characters, '?' = one character.
fn glob_match(pat: &[u8], name: &[u8]) -> bool {
    if pat.is_empty() {
        return name.is_empty();
    }
    match pat[0] {
        b'*' => {
            let mut i = 0usize;
            loop {
                if glob_match(&pat[1..], &name[i..]) {
                    return true;
                }
                if i >= name.len() {
                    return false;
                }
                i += 1;
            }
        }
        b'?' => !name.is_empty() && glob_match(&pat[1..], &name[1..]),
        c => !name.is_empty() && name[0] == c && glob_match(&pat[1..], &name[1..]),
    }
}

fn has_glob(s: &str) -> bool {
    s.bytes().any(|c| c == b'*' || c == b'?')
}

/// Split "/mnt/*.txt" into ("/mnt", "*.txt"); "*.txt" -> (".", "*.txt").
fn split_glob(pattern: &str) -> (PathBuf, &str) {
    match pattern.rfind('/') {
        Some(0) => (PathBuf::from("/"), &pattern[1..]),
        Some(i) => {
            let mut d = PathBuf::new();
            d.push(&pattern[..i]);
            (d, &pattern[i + 1..])
        }
        None => (PathBuf::from("."), pattern),
    }
}

/// List the entries of DIR that match PAT (no trailing newline handling here).
fn glob_each(dir: &PathBuf, pat: &str, mut f: impl FnMut(&str)) {
    let fd = unsafe { openat(dir.as_ptr(), O_RDONLY | O_DIRECTORY, 0) };
    if fd < 0 {
        out!("ls: cannot open '{}': error {}\n", dir.as_str(), -fd);
        return;
    }
    let mut buf = [0u8; 4096];
    loop {
        let n = unsafe { getdents64(fd, buf.as_mut_ptr(), buf.len()) };
        if n <= 0 {
            break;
        }
        let mut off = 0usize;
        while off < n as usize {
            let reclen = u16::from_le_bytes([buf[off + 16], buf[off + 17]]) as usize;
            let name_b = &buf[off + 19..off + reclen];
            let mut nl = 0;
            while nl < name_b.len() && name_b[nl] != 0 {
                nl += 1;
            }
            if let Ok(name) = core::str::from_utf8(&name_b[..nl]) {
                if name != "." && name != ".." && glob_match(pat.as_bytes(), name.as_bytes()) {
                    f(name);
                }
            }
            off += reclen;
        }
    }
    unsafe {
        close(fd);
    }
}

/// Delete a directory tree (rm -r).
fn remove_tree(path: &str) {
    let p = PathBuf::from(path);
    let fd = unsafe { openat(p.as_ptr(), O_RDONLY | O_DIRECTORY, 0) };
    if fd >= 0 {
        let mut buf = [0u8; 4096];
        loop {
            let n = unsafe { getdents64(fd, buf.as_mut_ptr(), buf.len()) };
            if n <= 0 {
                break;
            }
            let mut off = 0usize;
            while off < n as usize {
                let reclen = u16::from_le_bytes([buf[off + 16], buf[off + 17]]) as usize;
                let dtype = buf[off + 18];
                let name_b = &buf[off + 19..off + reclen];
                let mut nl = 0;
                while nl < name_b.len() && name_b[nl] != 0 {
                    nl += 1;
                }
                if let Ok(name) = core::str::from_utf8(&name_b[..nl]) {
                    if name != "." && name != ".." {
                        let mut cp = PathBuf::from(path);
                        cp.push("/");
                        cp.push(name);
                        if dtype == 4 {
                            remove_tree(cp.as_str());
                        } else {
                            unsafe {
                                unlink(cp.as_ptr());
                            }
                        }
                    }
                }
                off += reclen;
            }
        }
        unsafe {
            close(fd);
        }
    }
    unsafe {
        rmdir(p.as_ptr());
    }
}

fn cmd_chmod(mode: Option<&str>, file: Option<&str>) {
    let (m, f) = match (mode, file) {
        (Some(m), Some(f)) => (m, f),
        _ => {
            out!("usage: chmod MODE FILE   (MODE is octal, e.g. 755)\n");
            return;
        }
    };
    let bits = match usize::from_str_radix(m, 8) {
        Ok(v) => v,
        Err(_) => {
            out!("chmod: invalid mode '{}'\n", m);
            return;
        }
    };
    let p = resolve(f);
    let r = unsafe { chmod(p.as_ptr(), bits) };
    if r < 0 {
        out!("chmod: {}: error {}\n", f, -r);
    }
}

/// `df` — statfs(2) on every mount point in /proc/mounts.
fn cmd_df() {
    let mut buf = [0u8; 8192];
    let n = read_file("/proc/mounts", &mut buf);
    if n <= 0 {
        out!("df: cannot read /proc/mounts (error {})\n", -n);
        return;
    }
    out!("FILESYSTEM       MOUNTPOINT      SIZE   USED   AVAIL\n");
    for line in core::str::from_utf8(&buf[..n as usize]).unwrap_or("").lines() {
        let mut it = line.split_whitespace();
        let dev = it.next().unwrap_or("-");
        let mnt = it.next().unwrap_or("-");
        let mut mp = PathBuf::from(mnt);
        let mut st = [0u8; 128];
        let r = unsafe { statfs(mp.as_ptr(), st.as_mut_ptr()) };
        if r < 0 {
            continue;
        }
        let bsize = u64::from_le_bytes([st[8], st[9], st[10], st[11], st[12], st[13], st[14], st[15]]);
        let blocks = u64::from_le_bytes([st[16], st[17], st[18], st[19], st[20], st[21], st[22], st[23]]);
        let bfree = u64::from_le_bytes([st[24], st[25], st[26], st[27], st[28], st[29], st[30], st[31]]);
        let bavail = u64::from_le_bytes([st[32], st[33], st[34], st[35], st[36], st[37], st[38], st[39]]);
        let total = blocks * bsize / (1024 * 1024);
        let used = (blocks - bfree) * bsize / (1024 * 1024);
        let avail = bavail * bsize / (1024 * 1024);
        out!("{:<16} {:<14} {:>5}M {:>5}M {:>5}M\n", dev, mnt, total, used, avail);
        let _ = &mut mp;
    }
}

fn cmd_sync() {
    unsafe {
        sync();
    }
}

fn cmd_reboot() {
    crate::zdm::audio::play_transition(crate::zdm::audio::AudioCue::Restart, 520);
    out!("ZikriyonOS: rebooting...\n");
    umount_all();
    log_line("shutdown: reboot");
    unsafe {
        sync();
        reboot(RB_AUTOBOOT);
    }
    loop {
        unsafe { core::arch::asm!("hlt", options(nomem, nostack)) };
    }
}

fn cmd_suspend() {
    crate::zdm::audio::play_transition(crate::zdm::audio::AudioCue::Sleep, 650);
    out!("ZikriyonOS: suspending to RAM...\n");
    unsafe {
        sync();
        let result = reboot(RB_SW_SUSPEND);
        if result < 0 {
            out!("suspend: kernel or platform does not support software suspend (error {})\n", result);
        } else {
            out!("ZikriyonOS: resumed from suspend.\n");
        }
    }
}

pub fn cmd_poweroff() {
    crate::zdm::audio::play_transition(crate::zdm::audio::AudioCue::Shutdown, 650);
    out!("ZikriyonOS: powering off...\n");
    umount_all();
    log_line("shutdown: poweroff");
    out!("ZikriyonOS: filesystems unmounted, disks synced\n");
    unsafe {
        sync();
        reboot(RB_POWER_OFF);
    }
    loop {
        unsafe { core::arch::asm!("hlt", options(nomem, nostack)) };
    }
}

fn halt() -> ! {
    unsafe {
        sync();
        reboot(RB_HALT_SYSTEM);
    }
    loop {
        unsafe { core::arch::asm!("hlt", options(nomem, nostack)) };
    }
}

// ---------- dispatcher ----------

// ---------- v1.18.0: TCP + wget (HTTP/1.0 GET over a TCP socket) ----------

/// Resolve NAME to the first A record (uses the DNS server from /etc/resolv.conf).
fn dns_resolve_a(name: &str, server: [u8; 4]) -> Option<[u8; 4]> {
    let fd = unsafe { socket(2, 2, 0) }; // AF_INET, SOCK_DGRAM
    if fd < 0 {
        return None;
    }
    let mut q = [0u8; 512];
    q[0] = 0x12;
    q[1] = 0x34;
    q[2] = 0x01;
    q[5] = 1;
    let mut n = 12usize;
    for label in name.split('.') {
        let lb = label.as_bytes();
        if lb.is_empty() || lb.len() > 63 || n + lb.len() + 2 >= q.len() {
            unsafe { close(fd) };
            return None;
        }
        q[n] = lb.len() as u8;
        n += 1;
        q[n..n + lb.len()].copy_from_slice(lb);
        n += lb.len();
    }
    q[n] = 0;
    n += 1;
    q[n] = 0;
    q[n + 1] = 1;
    q[n + 2] = 0;
    q[n + 3] = 1;
    n += 4;
    let mut sa = [0u8; 16];
    sa[0] = 2;
    sa[3] = 53;
    sa[4..8].copy_from_slice(&server);
    if unsafe { sendto(fd, q.as_ptr(), n, 0, sa.as_ptr(), 16) } < 0 {
        unsafe { close(fd) };
        return None;
    }
    let mut pf = [PollFd { fd: fd as i32, events: 1, revents: 0 }];
    let pr = unsafe { poll(pf.as_mut_ptr(), 1, 3000) };
    if pr <= 0 || pf[0].revents & 1 == 0 {
        unsafe { close(fd) };
        return None;
    }
    let mut resp = [0u8; 512];
    let mut from = [0u8; 16];
    let mut flen = 16usize;
    let rn = unsafe { recvfrom(fd, resp.as_mut_ptr(), resp.len(), 0, from.as_mut_ptr(), &mut flen) };
    unsafe { close(fd) };
    if rn < 12 {
        return None;
    }
    let rn = rn as usize;
    if resp[3] & 0x0f != 0 {
        return None;
    }
    let ancount = ((resp[6] as usize) << 8) | resp[7] as usize;
    let qdcount = ((resp[4] as usize) << 8) | resp[5] as usize;
    let mut p = 12usize;
    let mut k = 0;
    while k < qdcount && p < rn {
        while p < rn {
            if resp[p] == 0 {
                p += 1;
                break;
            }
            if resp[p] & 0xc0 == 0xc0 {
                p += 2;
                break;
            }
            p += resp[p] as usize + 1;
        }
        p += 4;
        k += 1;
    }
    let mut i = 0;
    while i < ancount && p + 12 <= rn {
        while p < rn {
            if resp[p] == 0 {
                p += 1;
                break;
            }
            if resp[p] & 0xc0 == 0xc0 {
                p += 2;
                break;
            }
            p += resp[p] as usize + 1;
        }
        if p + 10 > rn {
            break;
        }
        let rtype = ((resp[p] as usize) << 8) | resp[p + 1] as usize;
        let rdlen = ((resp[p + 8] as usize) << 8) | resp[p + 9] as usize;
        p += 10;
        if rtype == 1 && rdlen == 4 && p + 4 <= rn {
            let mut ip = [0u8; 4];
            ip.copy_from_slice(&resp[p..p + 4]);
            return Some(ip);
        }
        p += rdlen;
        i += 1;
    }
    None
}

/// `wget http://HOST[:PORT]/PATH [OUTFILE]` — HTTP/1.0 GET over a TCP socket.
// ---------- v8.0.0: Zinkyte — browser (search + open) ----------

/// Search engines: (name, search URL prefix). "zinkyte" is the default.
const Z_ENGINES: [(&str, &str); 5] = [
    ("zinkyte", "https://zinkyte.com/search?q="),
    ("google", "https://www.google.com/search?q="),
    ("bing", "https://www.bing.com/search?q="),
    ("duckduckgo", "https://html.duckduckgo.com/html/?q="),
    ("brevo", "https://www.brevo.com/?s="),
];

fn z_engine_idx() -> usize {
    let mut b = [0u8; 64];
    let n = unsafe { read_file("/etc/zinkte.conf", &mut b) };
    if n <= 0 {
        return 0;
    }
    let t = core::str::from_utf8(&b[..n as usize]).unwrap_or("");
    let mut i = 0usize;
    while i < Z_ENGINES.len() {
        if t.contains(Z_ENGINES[i].0) {
            return i;
        }
        i += 1;
    }
    0
}

fn z_url_encode(q: &str, out: &mut [u8; 256]) -> usize {
    let mut n = 0usize;
    for &c in q.as_bytes() {
        if c == b' ' {
            out[n] = b'+';
            n += 1;
        } else if c.is_ascii_alphanumeric() || c == b'-' || c == b'_' || c == b'.' || c == b'~' || c == b':' || c == b'/' {
            out[n] = c;
            n += 1;
        } else if n + 3 < 256 {
            out[n] = b'%';
            let hi = b"0123456789ABCDEF"[(c >> 4) as usize];
            let lo = b"0123456789ABCDEF"[(c & 15) as usize];
            out[n + 1] = hi;
            out[n + 2] = lo;
            n += 3;
        }
    }
    n
}


/// Zinkyte HTML view: print /tmp/zk.out with tags stripped and basic entities decoded.
fn zk_show_html() {
    let mut b = [0u8; 16384];
    let n = unsafe { read_file("/tmp/zk.out", &mut b) };
    if n <= 0 {
        out!("Zinkyte: koi page nahi mila\n");
        return;
    }
    let raw = &b[..n as usize];
    let mut line = [0u8; 120];
    let mut ll = 0usize;
    let mut in_tag = false;
    let mut lines_out = 0usize;
    let mut i = 0usize;
    while i < raw.len() && lines_out < 60 {
        let c = raw[i];
        if c == b'<' {
            in_tag = true;
            i += 1;
            continue;
        }
        if c == b'>' {
            in_tag = false;
            i += 1;
            continue;
        }
        if in_tag {
            i += 1;
            continue;
        }
        if c == b'\n' || c == b'\r' {
            if ll > 0 {
                out!("{}\n", core::str::from_utf8(&line[..ll]).unwrap_or(""));
                lines_out += 1;
                ll = 0;
            }
            i += 1;
            continue;
        }
        if c == b'&' {
            // skip entities: &...;
            let mut j = i + 1;
            let mut k = 0usize;
            while j < raw.len() && k < 8 && raw[j] != b';' {
                j += 1;
                k += 1;
            }
            if j < raw.len() && raw[j] == b';' {
                let e = &raw[i + 1..j];
                let ch: u8 = if e == b"amp" { b'&' } else if e == b"lt" { b'<' } else if e == b"gt" { b'>' } else if e == b"quot" { b'"' } else if e == b"nbsp" { b' ' } else { b' ' };
                if ll < 118 {
                    line[ll] = ch;
                    ll += 1;
                }
                i = j + 1;
                continue;
            }
        }
        if c >= 0x20 && c < 0x7f {
            if ll < 118 {
                line[ll] = c;
                ll += 1;
            }
        }
        i += 1;
    }
    if ll > 0 {
        out!("{}\n", core::str::from_utf8(&line[..ll]).unwrap_or(""));
    }
    if lines_out == 0 && ll == 0 {
        out!("Zinkyte: page khali hai\n");
    }
}

/// `zinkyte` — the Zinkyte browser: search or open a URL.
///   zinkyte <query|https://url>   search with the current engine / open the page
///   zinkyte engine [name]         show or switch the search engine
///   zinkyte                       help + engine list
fn cmd_zinkyte(arg: Option<&str>, arg2: Option<&str>) {
    let idx = z_engine_idx();
    match arg {
        None => {
            out!("Zinkyte — browser (search + open)\n");
            out!("  zinkyte <query>            search\n");
            out!("  zinkyte https://host/path  open a page\n");
            out!("  zinkyte engine [name]      switch the search engine\n");
            out!("engines:");
            let mut i = 0usize;
            while i < Z_ENGINES.len() {
                out!("  {}{}", Z_ENGINES[i].0, if i == idx { " *" } else { "" });
                i += 1;
            }
            out!("\nnote: Zinkyte search server abhi live nahi hai (zinkyte.com band) —\n");
            out!("      tab tak google / bing / duckduckgo se search karo.\n");
            return;
        }
        Some("engine") => {
            match arg2 {
                None => {
                    out!("engine: {} (zinkyte, google, bing, duckduckgo, brevo)\n", Z_ENGINES[idx].0);
                }
                Some(name) => {
                    let mut i = 0usize;
                    let mut hit = 99usize;
                    while i < Z_ENGINES.len() {
                        if Z_ENGINES[i].0 == name {
                            hit = i;
                        }
                        i += 1;
                    }
                    if hit == 99 {
                        out!("zinkyte: unknown engine '{}' (zinkyte, google, bing, duckduckgo, brevo)\n", name);
                        return;
                    }
                    let mut buf = [0u8; 32];
                    let pre = b"engine ";
                    buf[..7].copy_from_slice(pre);
                    buf[7..7 + name.len()].copy_from_slice(name.as_bytes());
                    buf[7 + name.len()] = b'\n';
                    let ok = write_text("/etc/zinkte.conf", core::str::from_utf8(&buf[..8 + name.len()]).unwrap_or("engine zinkyte\n"));
                    out!("engine: {}{}\n", name, if ok { "" } else { " (saving failed)" });
                }
            }
        }
        Some(q) => {
            if q.starts_with("http://") || q.starts_with("https://") {
                out!("Zinkyte: open {}\n", q);
                cmd_wget(Some(q), Some("/tmp/zk.out"));
                zk_show_html();
                return;
            }
            let mut url = [0u8; 300];
            let pre = Z_ENGINES[idx].1.as_bytes();
            url[..pre.len()].copy_from_slice(pre);
            let mut qb = [0u8; 256];
            let qn = z_url_encode(q, &mut qb);
            url[pre.len()..pre.len() + qn].copy_from_slice(&qb[..qn]);
            let u = core::str::from_utf8(&url[..pre.len() + qn]).unwrap_or("");
            out!("Zinkyte: search \"{}\" via {}\n", q, Z_ENGINES[idx].0);
            if idx == 0 {
                out!("Zinkyte search server abhi live nahi hai — 'zinkyte engine google' se switch karo.\n");
            }
            cmd_wget(Some(u), Some("/tmp/zk.out"));
            zk_show_html();
        }
    }
}

fn cmd_wget(arg: Option<&str>, arg2: Option<&str>) {
    let url = match arg {
        Some(u) => u,
        None => {
            out!("usage: wget http://HOST[:PORT]/PATH [OUTFILE]   (https:// bhi chalta hai)\n");
            return;
        }
    };
    let (tls, rest) = if let Some(r) = url.strip_prefix("http://") {
        (false, r)
    } else if let Some(r) = url.strip_prefix("https://") {
        (true, r)
    } else {
        out!("wget: URL http:// ya https:// se shuru hona chahiye\n");
        return;
    };
    let (hostport, path) = match rest.find('/') {
        Some(i) => (&rest[..i], &rest[i..]),
        None => (rest, "/"),
    };
    let default_port: u16 = if tls { 443 } else { 80 };
    let (host, port) = match hostport.find(':') {
        Some(i) => (&hostport[..i], hostport[i + 1..].parse::<u16>().unwrap_or(default_port)),
        None => (hostport, default_port),
    };
    if host.is_empty() {
        out!("wget: bad URL\n");
        return;
    }
    let ip = match parse_ip(host) {
        Some(v) => v,
        None => match dns_resolve_a(host, dns_server()) {
            Some(v) => v,
            None => {
                out!("wget: cannot resolve {}\n", host);
                if !net_configured() {
                    out!("wget: no IPv4 address on any interface — run: dhcp eth0  (or ifconfig eth0 10.0.2.15 255.255.255.0)\n");
                }
                set_status(1);
                return;
            }
        },
    };
    let fd = unsafe { socket(2, 1, 0) }; // AF_INET, SOCK_STREAM
    if fd < 0 {
        out!("wget: socket failed: error {}\n", -fd);
        return;
    }
    let mut sa = [0u8; 16];
    sa[0] = 2;
    sa[2] = (port >> 8) as u8;
    sa[3] = port as u8;
    sa[4..8].copy_from_slice(&ip);
    let r = unsafe { connect(fd, sa.as_ptr(), 16) };
    if r < 0 {
        out!("wget: connect {}:{} failed: error {}\n", ip_str(&ip), port, -r);
        set_status(1);
        unsafe { close(fd) };
        return;
    }
    if tls {
        if !crate::tls::tls_connect(fd, host) {
            out!("wget: TLS handshake failed ({})\n", host);
            set_status(1);
            unsafe { close(fd) };
            return;
        }
        out!("wget: TLS 1.3 handshake ok (ChaCha20-Poly1305)\n");
    }
    // build the request
    let mut req = [0u8; 512];
    let mut n = 0usize;
    let mut push = |t: &str, n: &mut usize| {
        for &c in t.as_bytes() {
            if *n < req.len() - 1 {
                req[*n] = c;
                *n += 1;
            }
        }
    };
    push("GET ", &mut n);
    push(path, &mut n);
    push(" HTTP/1.0\r\nHost: ", &mut n);
    push(host, &mut n);
    push("\r\nUser-Agent: zik-sh/1.18 (ZikriyonOS)\r\nConnection: close\r\n\r\n", &mut n);
    if tls {
        if unsafe { crate::tls::tls_write(fd, &req[..n]) } < 0 {
            out!("wget: TLS send failed\n");
            set_status(1);
            unsafe { close(fd) };
            return;
        }
    } else {
        let mut off = 0usize;
        while off < n {
            let w = unsafe { write(fd, req.as_ptr().add(off), n - off) };
            if w <= 0 {
                out!("wget: send failed: error {}\n", -w);
                unsafe { close(fd) };
                return;
            }
            off += w as usize;
        }
    }
    // read the response
    let mut buf = [0u8; 4096];
    let mut hdr_done = false;
    let mut body: usize = 0;
    let mut status = 0u32;
    let mut hdr = [0u8; 4096];
    let mut hlen = 0usize;
    let mut outfd: isize = -1;
    let mut written = 0usize;
    let mut first = true;
    loop {
        let rn = if tls {
            unsafe { crate::tls::tls_read(fd, &mut buf) }
        } else {
            unsafe { read(fd, buf.as_mut_ptr(), buf.len()) }
        };
        if rn <= 0 {
            break;
        }
        let rn = rn as usize;
        let mut start = 0usize;
        if !hdr_done {
            // collect the header until \r\n\r\n
            let mut i = 0;
            while i < rn && hlen < hdr.len() {
                hdr[hlen] = buf[i];
                hlen += 1;
                i += 1;
                if hlen >= 4 && hdr[hlen - 4] == b'\r' && hdr[hlen - 3] == b'\n' && hdr[hlen - 2] == b'\r' && hdr[hlen - 1] == b'\n' {
                    hdr_done = true;
                    start = i;
                    break;
                }
            }
            if hdr_done && first {
                first = false;
                let h = core::str::from_utf8(&hdr[..hlen]).unwrap_or("");
                // parse the status line: HTTP/1.x NNN ...
                let line = h.split("\r\n").next().unwrap_or("");
                let mut it = line.split_whitespace();
                let _ver = it.next().unwrap_or("");
                status = it.next().and_then(|c| c.parse().ok()).unwrap_or(0);
                out!("wget: {} {}\n", status, it.next().unwrap_or(""));
                if status != 200 {
                    out!("wget: server returned HTTP {}\n", status);
                    set_status(1);
                    unsafe { close(fd) };
                    return;
                }
                if let Some(f) = arg2 {
                    let p = resolve(f);
                    outfd = unsafe { openat(p.as_ptr(), O_WRONLY | O_CREAT | O_TRUNC, 0o644) };
                    if outfd < 0 {
                        out!("wget: cannot create {}: error {}\n", f, -outfd);
                        unsafe { close(fd) };
                        return;
                    }
                }
            }
            if !hdr_done {
                continue;
            }
        }
        // body bytes: buf[start..rn]
        let b = &buf[start..rn];
        body += b.len();
        if outfd >= 0 {
            let mut o = 0usize;
            while o < b.len() {
                let w = unsafe { write(outfd, b.as_ptr().add(o), b.len() - o) };
                if w <= 0 {
                    break;
                }
                o += w as usize;
            }
            written += b.len();
        } else {
            if let Ok(t) = core::str::from_utf8(b) {
                put(t);
            }
        }
    }
    unsafe { close(fd) };
    if outfd >= 0 {
        unsafe { close(outfd) };
        out!("\nwget: saved {} bytes to {}\n", written, arg2.unwrap_or(""));
    } else {
        out!("\nwget: received {} bytes\n", body);
    }
}

// ---------- v1.17.0: DHCP client (DISCOVER -> OFFER -> REQUEST -> ACK) ----------

/// Read the MAC address of DEV from /sys/class/net/<dev>/address ("52:54:00:12:34:56").
fn mac_of(dev: &str) -> Option<[u8; 6]> {
    let mut p = PathBuf::from("/sys/class/net/");
    p.push(dev);
    p.push("/address");
    let mut b = [0u8; 64];
    let n = read_file(p.as_str(), &mut b);
    if n <= 0 {
        return None;
    }
    let s = core::str::from_utf8(&b[..n as usize]).unwrap_or("").trim();
    let mut out = [0u8; 6];
    let mut i = 0usize;
    for part in s.split(':') {
        if i >= 6 {
            return None;
        }
        out[i] = u8::from_str_radix(part, 16).ok()?;
        i += 1;
    }
    if i != 6 {
        return None;
    }
    Some(out)
}

/// Build a DHCP message (BOOTP header + options) into BUF; returns its length.
/// mtype: 1 = DISCOVER, 3 = REQUEST. `req_ip`/`server_id` are used for REQUEST.
fn dhcp_build(
    buf: &mut [u8],
    mtype: u8,
    xid: u32,
    mac: &[u8; 6],
    req_ip: Option<[u8; 4]>,
    server_id: Option<[u8; 4]>,
) -> usize {
    for b in buf.iter_mut() {
        *b = 0;
    }
    buf[0] = 1; // BOOTREQUEST
    buf[1] = 1; // Ethernet
    buf[2] = 6; // hlen
    buf[3] = 0;
    buf[4] = (xid >> 24) as u8;
    buf[5] = (xid >> 16) as u8;
    buf[6] = (xid >> 8) as u8;
    buf[7] = xid as u8;
    buf[10] = 0x80; // flags: broadcast
    buf[11] = 0;
    buf[28..34].copy_from_slice(mac); // chaddr
    buf[236] = 99;
    buf[237] = 130;
    buf[238] = 83;
    buf[239] = 99; // magic cookie
    let mut o = 240usize;
    buf[o] = 53;
    buf[o + 1] = 1;
    buf[o + 2] = mtype;
    o += 3;
    if let Some(ip) = req_ip {
        buf[o] = 50;
        buf[o + 1] = 4;
        buf[o + 2..o + 6].copy_from_slice(&ip);
        o += 6;
    }
    if let Some(sid) = server_id {
        buf[o] = 54;
        buf[o + 1] = 4;
        buf[o + 2..o + 6].copy_from_slice(&sid);
        o += 6;
    }
    // parameter request list: subnet mask, router, dns, domain
    buf[o] = 55;
    buf[o + 1] = 4;
    buf[o + 2] = 1;
    buf[o + 3] = 3;
    buf[o + 4] = 6;
    buf[o + 5] = 15;
    o += 6;
    buf[o] = 255;
    o += 1;
    if o < 300 {
        300
    } else {
        o
    }
}

/// Parse a DHCP reply: returns (message type, yiaddr, mask, router, dns, server id, lease).
struct DhcpReply {
    mtype: u8,
    yiaddr: [u8; 4],
    mask: Option<[u8; 4]>,
    router: Option<[u8; 4]>,
    dns: Option<[u8; 4]>,
    server: Option<[u8; 4]>,
    lease: Option<u32>,
}

fn dhcp_parse(buf: &[u8], n: usize) -> Option<DhcpReply> {
    if n < 240 || buf[0] != 2 || buf[236] != 99 || buf[237] != 130 || buf[238] != 83 || buf[239] != 99 {
        return None;
    }
    let mut r = DhcpReply {
        mtype: 0,
        yiaddr: [0; 4],
        mask: None,
        router: None,
        dns: None,
        server: None,
        lease: None,
    };
    r.yiaddr.copy_from_slice(&buf[16..20]);
    let mut i = 240usize;
    while i < n {
        let code = buf[i];
        if code == 255 {
            break;
        }
        if code == 0 {
            i += 1;
            continue;
        }
        if i + 1 >= n {
            break;
        }
        let len = buf[i + 1] as usize;
        if i + 2 + len > n {
            break;
        }
        let val = &buf[i + 2..i + 2 + len];
        match code {
            53 if len >= 1 => r.mtype = val[0],
            1 if len >= 4 => {
                let mut v = [0u8; 4];
                v.copy_from_slice(&val[..4]);
                r.mask = Some(v);
            }
            3 if len >= 4 => {
                let mut v = [0u8; 4];
                v.copy_from_slice(&val[..4]);
                r.router = Some(v);
            }
            6 if len >= 4 => {
                let mut v = [0u8; 4];
                v.copy_from_slice(&val[..4]);
                r.dns = Some(v);
            }
            54 if len >= 4 => {
                let mut v = [0u8; 4];
                v.copy_from_slice(&val[..4]);
                r.server = Some(v);
            }
            51 if len >= 4 => {
                r.lease = Some(u32::from_be_bytes([val[0], val[1], val[2], val[3]]));
            }
            _ => {}
        }
        i += 2 + len;
    }
    if r.mtype == 0 {
        return None;
    }
    Some(r)
}

/// Apply IPv4 + netmask + up on DEV (same ioctls as ifconfig).
fn apply_ip(dev: &str, ip: [u8; 4], mask: Option<[u8; 4]>) {
    let fd = unsafe { socket(2, 2, 0) };
    if fd < 0 {
        return;
    }
    let mut r = ifreq_make(dev, Some(ip));
    unsafe { ioctl(fd, 0x8916, r.as_mut_ptr() as usize) };
    if let Some(m) = mask {
        let mut rm = ifreq_make(dev, Some(m));
        unsafe { ioctl(fd, 0x891c, rm.as_mut_ptr() as usize) };
    }
    let mut rf = ifreq_make(dev, None);
    if unsafe { ioctl(fd, 0x8913, rf.as_mut_ptr() as usize) } == 0 {
        let mut flags = u16::from_le_bytes([rf[16], rf[17]]);
        flags |= 0x1 | 0x40;
        let fb = flags.to_le_bytes();
        rf[16] = fb[0];
        rf[17] = fb[1];
        unsafe { ioctl(fd, 0x8914, rf.as_mut_ptr() as usize) };
    }
    unsafe { close(fd) };
}

/// Bring a link up (IFF_UP | IFF_RUNNING) without setting an address — DHCP needs this.
fn link_up(dev: &str) {
    let fd = unsafe { socket(2, 2, 0) };
    if fd < 0 {
        return;
    }
    let mut rf = ifreq_make(dev, None);
    if unsafe { ioctl(fd, 0x8913, rf.as_mut_ptr() as usize) } == 0 {
        let mut flags = u16::from_le_bytes([rf[16], rf[17]]);
        flags |= 0x1 | 0x40;
        let fb = flags.to_le_bytes();
        rf[16] = fb[0];
        rf[17] = fb[1];
        unsafe { ioctl(fd, 0x8914, rf.as_mut_ptr() as usize) };
    }
    unsafe { close(fd) };
}

/// `dhcp [DEV]` — DHCP client: DISCOVER -> OFFER -> REQUEST -> ACK, then set IPv4.
fn cmd_dhcp(arg: Option<&str>) {
    let dev = arg.unwrap_or("eth0");
    let mac = match mac_of(dev) {
        Some(m) => m,
        None => {
            out!("dhcp: no such interface '{}' (try: netinfo)\n", dev);
            return;
        }
    };
    link_up(dev); // the link must be up before any packet can be sent
    let fd = unsafe { socket(2, 2, 0) }; // AF_INET, SOCK_DGRAM
    if fd < 0 {
        out!("dhcp: socket failed: error {}\n", -fd);
        return;
    }
    let one: i32 = 1;
    unsafe {
        setsockopt(fd, 1, 6, &one as *const i32 as *const u8, 4); // SO_BROADCAST = 6
        // SO_BINDTODEVICE = 25
        let mut nb = [0u8; 16];
        let b = dev.as_bytes();
        let n = if b.len() > 15 { 15 } else { b.len() };
        nb[..n].copy_from_slice(&b[..n]);
        setsockopt(fd, 1, 25, nb.as_ptr(), n + 1);
    }
    // bind to 0.0.0.0:68
    let mut sa = [0u8; 16];
    sa[0] = 2;
    sa[3] = 68;
    if unsafe { bind(fd, sa.as_ptr(), 16) } < 0 {
        out!("dhcp: bind :68 failed (already running?)\n");
    }
    let mut dst = [0u8; 16];
    dst[0] = 2;
    dst[3] = 67; // port 67
    dst[4] = 255;
    dst[5] = 255;
    dst[6] = 255;
    dst[7] = 255;

    let xid: u32 = 0x5A49_4B00 | (unsafe { mono_ms() } as u32 & 0xff);
    let mut pkt = [0u8; 300];
    let plen = dhcp_build(&mut pkt, 1, xid, &mac, None, None);
    out!("dhcp: sending DISCOVER on {} ...\n", dev);
    let r = unsafe { sendto(fd, pkt.as_ptr(), plen, 0, dst.as_ptr(), 16) };
    if r < 0 {
        out!("dhcp: sendto failed: error {}\n", -r);
        unsafe { close(fd) };
        return;
    }
    let mut resp = [0u8; 512];
    let mut from = [0u8; 16];
    let mut flen = 16usize;
    let mut got_offer: Option<DhcpReply> = None;
    let mut tries = 0;
    while tries < 3 && got_offer.is_none() {
        tries += 1;
        let mut pf = [PollFd { fd: fd as i32, events: 1, revents: 0 }];
        let pr = unsafe { poll(pf.as_mut_ptr(), 1, 2000) };
        if pr <= 0 || pf[0].revents & 1 == 0 {
            continue;
        }
        let n = unsafe { recvfrom(fd, resp.as_mut_ptr(), resp.len(), 0, from.as_mut_ptr(), &mut flen) };
        if n <= 0 {
            continue;
        }
        if let Some(rep) = dhcp_parse(&resp, n as usize) {
            if rep.mtype == 2 {
                got_offer = Some(rep);
            }
        }
    }
    let offer = match got_offer {
        Some(o) => o,
        None => {
            out!("dhcp: no OFFER received (is the NIC connected / up?)\n");
            unsafe { close(fd) };
            return;
        }
    };
    out!("dhcp: OFFER {}\n", ip_str(&offer.yiaddr));
    let server = offer.server.unwrap_or([0, 0, 0, 0]);
    // REQUEST
    let plen = dhcp_build(&mut pkt, 3, xid, &mac, Some(offer.yiaddr), Some(server));
    let r = unsafe { sendto(fd, pkt.as_ptr(), plen, 0, dst.as_ptr(), 16) };
    if r < 0 {
        out!("dhcp: REQUEST sendto failed: error {}\n", -r);
        unsafe { close(fd) };
        return;
    }
    let mut ack: Option<DhcpReply> = None;
    let mut tries = 0;
    while tries < 3 && ack.is_none() {
        tries += 1;
        let mut pf = [PollFd { fd: fd as i32, events: 1, revents: 0 }];
        let pr = unsafe { poll(pf.as_mut_ptr(), 1, 2000) };
        if pr <= 0 || pf[0].revents & 1 == 0 {
            continue;
        }
        let n = unsafe { recvfrom(fd, resp.as_mut_ptr(), resp.len(), 0, from.as_mut_ptr(), &mut flen) };
        if n <= 0 {
            continue;
        }
        if let Some(rep) = dhcp_parse(&resp, n as usize) {
            if rep.mtype == 5 {
                ack = Some(rep);
            }
        }
    }
    unsafe { close(fd) };
    let ack = match ack {
        Some(a) => a,
        None => {
            out!("dhcp: no ACK received\n");
            return;
        }
    };
    apply_ip(dev, ack.yiaddr, ack.mask);
    out!(
        "dhcp: {} = {} mask {} router {} dns {}\n",
        dev,
        ip_str(&ack.yiaddr),
        ip_str(&ack.mask.unwrap_or([255, 255, 255, 0])),
        ip_str(&ack.router.unwrap_or(server)),
        ip_str(&ack.dns.unwrap_or([10, 0, 2, 3]))
    );
    if let Some(l) = ack.lease {
        out!("dhcp: lease {} s\n", l);
    }
}

// ---------- v1.15.0: DNS lookup (nslookup via UDP socket) + zikfetch ----------

/// Read the DNS server from /etc/resolv.conf ("nameserver X.Y.Z.W"); default 10.0.2.3.
fn dns_server() -> [u8; 4] {
    let mut buf = [0u8; 256];
    let n = read_file("/etc/resolv.conf", &mut buf);
    if n > 0 {
        let text = core::str::from_utf8(&buf[..n as usize]).unwrap_or("");
        for line in text.lines() {
            let l = line.trim();
            if let Some(rest) = l.strip_prefix("nameserver") {
                if let Some(ip) = parse_ip(rest.trim()) {
                    return ip;
                }
            }
        }
    }
    [10, 0, 2, 3]
}

/// True if some interface has an IPv4 address (SIOCGIFADDR on eth0/eth1/enp0s3).
fn net_configured() -> bool {
    let fd = unsafe { socket(2, 2, 0) };
    if fd < 0 {
        return false;
    }
    for dev in ["eth0", "eth1", "enp0s3", "enp0s8"] {
        let mut r = ifreq_make(dev, None);
        if unsafe { ioctl(fd, 0x8915, r.as_mut_ptr() as usize) } == 0 {
            // ifr_addr is a sockaddr_in at offset 16: family at 16, addr at 20
            let ip = [r[20], r[21], r[22], r[23]];
            if ip != [0, 0, 0, 0] {
                unsafe { close(fd) };
                return true;
            }
        }
    }
    unsafe { close(fd) };
    false
}

/// `nslookup NAME [SERVER]` — DNS A-record lookup over a UDP socket.
fn cmd_nslookup(arg: Option<&str>, arg2: Option<&str>) {
    let name = match arg {
        Some(n) => n,
        None => {
            out!("usage: nslookup NAME [SERVER]   (e.g. nslookup example.com)\n");
            return;
        }
    };
    let server = match arg2.and_then(parse_ip) {
        Some(v) => v,
        None => dns_server(),
    };
    let fd = unsafe { socket(2, 2, 0) }; // AF_INET, SOCK_DGRAM
    if fd < 0 {
        out!("nslookup: socket failed: error {}\n", -fd);
        return;
    }
    // build the DNS query
    let mut q = [0u8; 512];
    q[0] = 0x12;
    q[1] = 0x34; // id
    q[2] = 0x01; // flags: RD
    q[3] = 0x00;
    q[5] = 1; // qdcount = 1
    let mut n = 12usize;
    for label in name.split('.') {
        let lb = label.as_bytes();
        if lb.is_empty() || lb.len() > 63 || n + lb.len() + 2 >= q.len() {
            out!("nslookup: bad name '{}'\n", name);
            unsafe { close(fd) };
            return;
        }
        q[n] = lb.len() as u8;
        n += 1;
        q[n..n + lb.len()].copy_from_slice(lb);
        n += lb.len();
    }
    q[n] = 0;
    n += 1;
    q[n] = 0;
    q[n + 1] = 1; // qtype A
    q[n + 2] = 0;
    q[n + 3] = 1; // qclass IN
    n += 4;

    let mut sa = [0u8; 16];
    sa[0] = 2;
    sa[2] = 0;
    sa[3] = 53; // port 53, big-endian
    sa[4..8].copy_from_slice(&server);
    let r = unsafe { sendto(fd, q.as_ptr(), n, 0, sa.as_ptr(), 16) };
    if r < 0 {
        out!("nslookup: sendto failed: error {}\n", -r);
        unsafe { close(fd) };
        return;
    }
    let mut pf = [PollFd { fd: fd as i32, events: 1, revents: 0 }];
    let pr = unsafe { poll(pf.as_mut_ptr(), 1, 3000) };
    if pr <= 0 || pf[0].revents & 1 == 0 {
        out!("nslookup: no reply from {}\n", ip_str(&server));
        if !net_configured() {
            out!("nslookup: no IPv4 address — run: dhcp eth0\n");
        }
        unsafe { close(fd) };
        return;
    }
    let mut resp = [0u8; 512];
    let mut from = [0u8; 16];
    let mut flen = 16usize;
    let rn = unsafe { recvfrom(fd, resp.as_mut_ptr(), resp.len(), 0, from.as_mut_ptr(), &mut flen) };
    unsafe { close(fd) };
    if rn < 12 {
        out!("nslookup: short reply\n");
        return;
    }
    let rn = rn as usize;
    let rcode = resp[3] & 0x0f;
    if rcode != 0 {
        out!("nslookup: server returned rcode {}\n", rcode);
        return;
    }
    let ancount = ((resp[6] as usize) << 8) | resp[7] as usize;
    let qdcount = ((resp[4] as usize) << 8) | resp[5] as usize;
    // skip the question section
    let mut p = 12usize;
    let mut k = 0;
    while k < qdcount && p < rn {
        while p < rn {
            if resp[p] == 0 {
                p += 1;
                break;
            }
            if resp[p] & 0xc0 == 0xc0 {
                p += 2;
                break;
            }
            p += resp[p] as usize + 1;
        }
        p += 4;
        k += 1;
    }
    let mut found = 0;
    let mut i = 0;
    while i < ancount && p + 12 <= rn {
        // skip the answer name
        while p < rn {
            if resp[p] == 0 {
                p += 1;
                break;
            }
            if resp[p] & 0xc0 == 0xc0 {
                p += 2;
                break;
            }
            p += resp[p] as usize + 1;
        }
        if p + 10 > rn {
            break;
        }
        let rtype = ((resp[p] as usize) << 8) | resp[p + 1] as usize;
        let rdlen = ((resp[p + 8] as usize) << 8) | resp[p + 9] as usize;
        p += 10;
        if rtype == 1 && rdlen == 4 && p + 4 <= rn {
            let mut ip = [0u8; 4];
            ip.copy_from_slice(&resp[p..p + 4]);
            out!("Name: {}\nAddress: {}\n", name, ip_str(&ip));
            found += 1;
        }
        p += rdlen;
        i += 1;
    }
    if found == 0 {
        out!("nslookup: no A record for {}\n", name);
    }
}

/// `zikfetch` — ZikriyonOS system info with the ZIKOS wordmark.
fn cmd_zikfetch() {
    let mut u = uname();
    out!("\n");
    out!("   ______ _ _    _          ____   ___  ____  \n");
    out!("  |__  /_(_) | _(_)_ __ _  _/ __ \\ / _ \\/ ___| \n");
    out!("    / /| | | |/ / | '__| || \\ | | | | | \\___ \\ \n");
    out!("   / /_| | |   <| | |  | || | |_| | |_| |___) |\n");
    out!("  /____|_|_|_|\\_\\_|_|   \\_, |\\___/ \\___/|____/ \n");
    out!("                         |__/                  \n");
    out!("\n");
    out!("  OS:      ZikriyonOS 32.0.0 (ZIKOS kernel)\n");
    out!("  Kernel:  {} {}\n", cstr(&u.release), cstr(&u.machine));
    out!("  Shell:   zik-sh (Rust, no_std, static, no BusyBox)\n");
    let mut b = [0u8; 128];
    let n = read_file("/proc/uptime", &mut b);
    if n > 0 {
        let t = core::str::from_utf8(&b[..n as usize]).unwrap_or("0");
        let secs: u64 = t.split_whitespace().next().unwrap_or("0").parse().unwrap_or(0);
        out!("  Uptime: {}h {}m {}s\n", secs / 3600, (secs % 3600) / 60, secs % 60);
    }
    let mut m = [0u8; 1024];
    let mn = read_file("/proc/meminfo", &mut m);
    if mn > 0 {
        for line in core::str::from_utf8(&m[..mn as usize]).unwrap_or("").lines() {
            if line.starts_with("MemTotal:") || line.starts_with("MemAvailable:") {
                out!("  {}\n", line.trim());
            }
        }
    }
    out!("  Host:    {}\n", prompt_host());
    out!("\n");
}

// ---------- v1.14.0: networking — netinfo, ifconfig, ping ----------

/// Parse "a.b.c.d" into 4 bytes.
fn parse_ip(s: &str) -> Option<[u8; 4]> {
    let mut out = [0u8; 4];
    let mut i = 0usize;
    let mut cur: u32 = 0;
    let mut digits = 0;
    for c in s.bytes() {
        if c == b'.' {
            if i >= 3 || digits == 0 || cur > 255 {
                return None;
            }
            out[i] = cur as u8;
            i += 1;
            cur = 0;
            digits = 0;
        } else if c.is_ascii_digit() {
            cur = cur * 10 + (c - b'0') as u32;
            digits += 1;
            if cur > 255 {
                return None;
            }
        } else {
            return None;
        }
    }
    if i != 3 || digits == 0 || cur > 255 {
        return None;
    }
    out[3] = cur as u8;
    Some(out)
}

fn fmt_ip(ip: &[u8; 4]) -> ([u8; 16], usize) {
    // no format! in no_std for &str building: build manually
    let mut b = [0u8; 16];
    let mut n = 0usize;
    for (k, part) in ip.iter().enumerate() {
        let mut v = *part;
        if v >= 100 {
            b[n] = b'0' + v / 100;
            n += 1;
            v %= 100;
        }
        if v >= 10 || *part >= 100 {
            b[n] = b'0' + v / 10;
            n += 1;
            v %= 10;
        }
        b[n] = b'0' + v;
        n += 1;
        if k < 3 {
            b[n] = b'.';
            n += 1;
        }
    }
    (b, n)
}

fn ip_str(ip: &[u8; 4]) -> &'static str {
    let (b, n) = fmt_ip(ip);
    // 4 rotating buffers, so several ip_str() results can be used in one out!()
    static mut IPBUF: [[u8; 16]; 4] = [[0; 16]; 4];
    static mut IPIDX: usize = 0;
    unsafe {
        let k = IPIDX % 4;
        IPIDX += 1;
        IPBUF[k][..n].copy_from_slice(&b[..n]);
        core::str::from_utf8(&IPBUF[k][..n]).unwrap_or("?")
    }
}

fn inet_checksum(data: &[u8]) -> u16 {
    let mut sum = 0u32;
    let mut i = 0usize;
    while i + 1 < data.len() {
        sum += ((data[i] as u32) << 8) | (data[i + 1] as u32);
        i += 2;
    }
    if i < data.len() {
        sum += (data[i] as u32) << 8;
    }
    while sum >> 16 != 0 {
        sum = (sum & 0xffff) + (sum >> 16);
    }
    !(sum as u16)
}

/// `netinfo` — list interfaces from /sys/class/net (MAC, state, MTU).
fn cmd_netinfo() {
    let dir = PathBuf::from("/sys/class/net");
    let mut any = false;
    glob_each(&dir, "*", |name| {
        any = true;
        let mut p = PathBuf::from("/sys/class/net/");
        p.push(name);
        p.push("/address");
        let mut b = [0u8; 64];
        let n = read_file(p.as_str(), &mut b);
        let mac = if n > 0 {
            core::str::from_utf8(&b[..n as usize]).unwrap_or("").trim()
        } else {
            "?"
        };
        let mut p2 = PathBuf::from("/sys/class/net/");
        p2.push(name);
        p2.push("/operstate");
        let mut b2 = [0u8; 32];
        let n2 = read_file(p2.as_str(), &mut b2);
        let st = if n2 > 0 {
            core::str::from_utf8(&b2[..n2 as usize]).unwrap_or("").trim()
        } else {
            "?"
        };
        let mut p3 = PathBuf::from("/sys/class/net/");
        p3.push(name);
        p3.push("/mtu");
        let mut b3 = [0u8; 16];
        let n3 = read_file(p3.as_str(), &mut b3);
        let mtu = if n3 > 0 {
            core::str::from_utf8(&b3[..n3 as usize]).unwrap_or("").trim()
        } else {
            "?"
        };
        out!("{:<8} state {:<8} mtu {:<5} mac {}\n", name, st, mtu, mac);
    });
    if !any {
        out!("netinfo: no interfaces in /sys/class/net (is a NIC present?)\n");
    }
}

/// Build an ifreq (40 bytes) for an ioctl on interface DEV.
fn ifreq_make(dev: &str, addr: Option<[u8; 4]>) -> [u8; 40] {
    let mut r = [0u8; 40];
    let b = dev.as_bytes();
    let n = if b.len() > 15 { 15 } else { b.len() };
    r[..n].copy_from_slice(&b[..n]);
    if let Some(ip) = addr {
        r[16] = 2; // AF_INET
        r[17] = 0;
        r[20..24].copy_from_slice(&ip);
    }
    r
}

/// `ifconfig DEV IP [NETMASK]` — configure IPv4 on an interface via ioctl,
/// then bring it up (IFF_UP). `ifconfig` alone shows netinfo.
fn cmd_ifconfig(dev: Option<&str>, ip: Option<&str>, mask: Option<&str>) {
    let dev = match dev {
        Some(d) => d,
        None => {
            cmd_netinfo();
            return;
        }
    };
    let ipb = match ip.and_then(parse_ip) {
        Some(v) => v,
        None => {
            out!("usage: ifconfig DEV IP [NETMASK]   (e.g. ifconfig eth0 10.0.2.15 255.255.255.0)\n");
            return;
        }
    };
    let fd = unsafe { socket(2, 2, 0) }; // AF_INET, SOCK_DGRAM
    if fd < 0 {
        out!("ifconfig: socket failed: error {}\n", -fd);
        return;
    }
    let mut r = ifreq_make(dev, Some(ipb));
    let rc = unsafe { ioctl(fd, 0x8916, r.as_mut_ptr() as usize) }; // SIOCSIFADDR
    if rc < 0 {
        out!("ifconfig: SIOCSIFADDR {} failed: error {}\n", dev, -rc);
    }
    if let Some(m) = mask {
        if let Some(mb) = parse_ip(m) {
            let mut rm = ifreq_make(dev, Some(mb));
            let rc = unsafe { ioctl(fd, 0x891c, rm.as_mut_ptr() as usize) }; // SIOCSIFNETMASK
            if rc < 0 {
                out!("ifconfig: SIOCSIFNETMASK failed: error {}\n", -rc);
            }
        }
    }
    // flags: get, set IFF_UP | IFF_RUNNING, put
    let mut rf = ifreq_make(dev, None);
    if unsafe { ioctl(fd, 0x8913, rf.as_mut_ptr() as usize) } == 0 {
        // ifr_flags is a short at offset 16
        let mut flags = u16::from_le_bytes([rf[16], rf[17]]);
        flags |= 0x1 | 0x40; // IFF_UP | IFF_RUNNING
        let fb = flags.to_le_bytes();
        rf[16] = fb[0];
        rf[17] = fb[1];
        let rc = unsafe { ioctl(fd, 0x8914, rf.as_mut_ptr() as usize) }; // SIOCSIFFLAGS
        if rc < 0 {
            out!("ifconfig: SIOCSIFFLAGS failed: error {}\n", -rc);
        }
    }
    unsafe {
        close(fd);
    }
    out!("ifconfig: {} = {} (up)\n", dev, ip_str(&ipb));
}

/// `ping IP [count]` — ICMP echo through an AF_INET raw socket (kernel does ARP/routing).
fn cmd_ping(arg: Option<&str>, arg2: Option<&str>) {
    let ip = match arg.and_then(parse_ip) {
        Some(v) => v,
        None => {
            out!("usage: ping IP [COUNT]   (e.g. ping 10.0.2.2)\n");
            return;
        }
    };
    let count: u32 = arg2.and_then(|s| s.parse().ok()).unwrap_or(3);
    let fd = unsafe { socket(2, 3, 1) }; // AF_INET, SOCK_RAW, IPPROTO_ICMP
    if fd < 0 {
        out!("ping: raw socket failed: error {}\n", -fd);
        return;
    }
    let mut sa = [0u8; 16];
    sa[0] = 2; // AF_INET
    sa[4..8].copy_from_slice(&ip);
    out!("PING {}: {} bytes of data\n", ip_str(&ip), 40);
    let mut ok = 0u32;
    let mut seq = 0u32;
    while seq < count {
        seq += 1;
        let mut pkt = [0u8; 40];
        pkt[0] = 8; // echo request
        pkt[1] = 0;
        pkt[4] = 0x12;
        pkt[5] = 0x34; // id
        pkt[6] = (seq >> 8) as u8;
        pkt[7] = seq as u8;
        let payload = b"ZIKOS";
        let mut k = 0;
        while k < payload.len() {
            pkt[8 + k] = payload[k];
            k += 1;
        }
        let ck = inet_checksum(&pkt);
        pkt[2] = (ck >> 8) as u8;
        pkt[3] = ck as u8;
        let t0 = unsafe { mono_ms() };
        let r = unsafe { sendto(fd, pkt.as_ptr(), pkt.len(), 0, sa.as_ptr(), 16) };
        if r < 0 {
            out!("ping: sendto failed: error {}\n", -r);
            break;
        }
        // wait up to 2 s for a reply
        let mut pf = [PollFd { fd: fd as i32, events: 1, revents: 0 }];
        let pr = unsafe { poll(pf.as_mut_ptr(), 1, 2000) };
        if pr <= 0 || pf[0].revents & 1 == 0 {
            out!("ping: seq={} timeout\n", seq);
            continue;
        }
        let mut buf = [0u8; 256];
        let mut from = [0u8; 16];
        let mut flen = 16usize;
        let n = unsafe { recvfrom(fd, buf.as_mut_ptr(), buf.len(), 0, from.as_mut_ptr(), &mut flen) };
        if n < 28 {
            out!("ping: short reply ({} bytes)\n", n);
            continue;
        }
        let ihl = ((buf[0] & 0x0f) as usize) * 4;
        if ihl + 8 > n as usize {
            out!("ping: bad IP header\n");
            continue;
        }
        if buf[ihl] == 0 && buf[ihl + 1] == 0 {
            // echo reply
            let rtt = unsafe { mono_ms() }.saturating_sub(t0);
            let mut rip = [0u8; 4];
            rip.copy_from_slice(&buf[12..16]);
            out!("{} bytes from {}: icmp_seq={} time={} ms\n", n, ip_str(&rip), seq, rtt);
            ok += 1;
        } else {
            out!("ping: unexpected ICMP type {}\n", buf[ihl]);
        }
    }
    unsafe {
        close(fd);
    }
    out!("--- {} ping statistics --- {} sent, {} received\n", ip_str(&ip), count, ok);
    if ok == 0 {
        set_status(1);
    }
}

// ---------- v1.13.0: shell variables ($NAME) and aliases ----------

const VAR_MAX: usize = 16;
const VAR_NAME_MAX: usize = 24;
const VAR_VAL_MAX: usize = 96;

static mut VAR_N: [[u8; VAR_NAME_MAX]; VAR_MAX] = [[0; VAR_NAME_MAX]; VAR_MAX];
static mut VAR_NL: [usize; VAR_MAX] = [0; VAR_MAX];
static mut VAR_V: [[u8; VAR_VAL_MAX]; VAR_MAX] = [[0; VAR_VAL_MAX]; VAR_MAX];
static mut VAR_VL: [usize; VAR_MAX] = [0; VAR_MAX];
static mut VAR_COUNT: usize = 0;

static mut AL_N: [[u8; VAR_NAME_MAX]; VAR_MAX] = [[0; VAR_NAME_MAX]; VAR_MAX];
static mut AL_NL: [usize; VAR_MAX] = [0; VAR_MAX];
static mut AL_V: [[u8; VAR_VAL_MAX]; VAR_MAX] = [[0; VAR_VAL_MAX]; VAR_MAX];
static mut AL_VL: [usize; VAR_MAX] = [0; VAR_MAX];
static mut AL_COUNT: usize = 0;
static mut ALIAS_DEPTH: usize = 0;

fn var_find(name: &str) -> Option<usize> {
    unsafe {
        let nb = name.as_bytes();
        let mut i = 0;
        while i < VAR_COUNT {
            if VAR_NL[i] == nb.len() && &VAR_N[i][..VAR_NL[i]] == nb {
                return Some(i);
            }
            i += 1;
        }
    }
    None
}

fn var_set(name: &str, val: &str) {
    unsafe {
        let nb = name.as_bytes();
        if nb.is_empty() || nb.len() >= VAR_NAME_MAX {
            return;
        }
        let idx = match var_find(name) {
            Some(i) => i,
            None => {
                if VAR_COUNT >= VAR_MAX {
                    out!("set: variable table is full\n");
                    return;
                }
                let i = VAR_COUNT;
                VAR_COUNT += 1;
                VAR_NL[i] = nb.len();
                VAR_N[i][..nb.len()].copy_from_slice(nb);
                i
            }
        };
        let vb = val.as_bytes();
        let n = if vb.len() > VAR_VAL_MAX { VAR_VAL_MAX } else { vb.len() };
        VAR_V[idx][..n].copy_from_slice(&vb[..n]);
        VAR_VL[idx] = n;
    }
}

fn var_get(name: &str) -> Option<&'static str> {
    match var_find(name) {
        Some(i) => unsafe { core::str::from_utf8(&VAR_V[i][..VAR_VL[i]]).ok() },
        None => None,
    }
}

fn var_unset(name: &str) {
    if let Some(i) = var_find(name) {
        unsafe {
            // shift down
            let mut j = i;
            while j + 1 < VAR_COUNT {
                VAR_N[j] = VAR_N[j + 1];
                VAR_NL[j] = VAR_NL[j + 1];
                VAR_V[j] = VAR_V[j + 1];
                VAR_VL[j] = VAR_VL[j + 1];
                j += 1;
            }
            VAR_COUNT -= 1;
        }
    }
}

/// Expand $NAME in a line into OUT; unknown names stay literal.
fn expand_vars(line: &str, out: &mut [u8]) -> usize {
    let b = line.as_bytes();
    let mut i = 0usize;
    let mut n = 0usize;
    while i < b.len() {
        if b[i] == b'$' && i + 1 < b.len() && b[i + 1] == b'?' {
            for &c in status_str().as_bytes() {
                if n + 1 < out.len() {
                    out[n] = c;
                    n += 1;
                }
            }
            i += 2;
            continue;
        }
        if b[i] == b'$' && i + 1 < b.len() {
            let start = i + 1;
            let mut j = start;
            while j < b.len() && (b[j].is_ascii_alphanumeric() || b[j] == b'_') {
                j += 1;
            }
            if j > start {
                if let Ok(name) = core::str::from_utf8(&b[start..j]) {
                    if let Some(v) = var_get(name) {
                        for &c in v.as_bytes() {
                            if n + 1 < out.len() {
                                out[n] = c;
                                n += 1;
                            }
                        }
                        i = j;
                        continue;
                    }
                }
            }
        }
        if n + 1 < out.len() {
            out[n] = b[i];
            n += 1;
        }
        i += 1;
    }
    n
}

fn alias_find(name: &str) -> Option<usize> {
    unsafe {
        let nb = name.as_bytes();
        let mut i = 0;
        while i < AL_COUNT {
            if AL_NL[i] == nb.len() && &AL_N[i][..AL_NL[i]] == nb {
                return Some(i);
            }
            i += 1;
        }
    }
    None
}

fn alias_set(name: &str, val: &str) {
    unsafe {
        let nb = name.as_bytes();
        if nb.is_empty() || nb.len() >= VAR_NAME_MAX {
            return;
        }
        let idx = match alias_find(name) {
            Some(i) => i,
            None => {
                if AL_COUNT >= VAR_MAX {
                    out!("alias: table is full\n");
                    return;
                }
                let i = AL_COUNT;
                AL_COUNT += 1;
                AL_NL[i] = nb.len();
                AL_N[i][..nb.len()].copy_from_slice(nb);
                i
            }
        };
        let vb = val.as_bytes();
        let n = if vb.len() > VAR_VAL_MAX { VAR_VAL_MAX } else { vb.len() };
        AL_V[idx][..n].copy_from_slice(&vb[..n]);
        AL_VL[idx] = n;
    }
}

fn alias_get(name: &str) -> Option<&'static str> {
    match alias_find(name) {
        Some(i) => unsafe { core::str::from_utf8(&AL_V[i][..AL_VL[i]]).ok() },
        None => None,
    }
}

fn alias_unset(name: &str) {
    if let Some(i) = alias_find(name) {
        unsafe {
            let mut j = i;
            while j + 1 < AL_COUNT {
                AL_N[j] = AL_N[j + 1];
                AL_NL[j] = AL_NL[j + 1];
                AL_V[j] = AL_V[j + 1];
                AL_VL[j] = AL_VL[j + 1];
                j += 1;
            }
            AL_COUNT -= 1;
        }
    }
}

fn cmd_set_line(rest: &str) {
    let rest = rest.trim();
    if rest.is_empty() {
        unsafe {
            if VAR_COUNT == 0 {
                out!("set: no variables\n");
            }
            let mut i = 0;
            while i < VAR_COUNT {
                out!(
                    "{}={}\n",
                    core::str::from_utf8(&VAR_N[i][..VAR_NL[i]]).unwrap_or(""),
                    core::str::from_utf8(&VAR_V[i][..VAR_VL[i]]).unwrap_or("")
                );
                i += 1;
            }
        }
        return;
    }
    let mut it = rest.splitn(2, ' ');
    let name = it.next().unwrap_or("");
    let val = it.next().unwrap_or("").trim();
    if name.is_empty() || val.is_empty() {
        out!("usage: set NAME VALUE   (use $NAME in commands)\n");
        return;
    }
    var_set(name, val);
}

fn cmd_alias_line(rest: &str) {
    let rest = rest.trim();
    if rest.is_empty() {
        unsafe {
            if AL_COUNT == 0 {
                out!("alias: no aliases\n");
            }
            let mut i = 0;
            while i < AL_COUNT {
                out!(
                    "{}={}\n",
                    core::str::from_utf8(&AL_N[i][..AL_NL[i]]).unwrap_or(""),
                    core::str::from_utf8(&AL_V[i][..AL_VL[i]]).unwrap_or("")
                );
                i += 1;
            }
        }
        return;
    }
    match rest.find('=') {
        Some(eq) => {
            let name = rest[..eq].trim();
            let val = rest[eq + 1..].trim();
            if name.is_empty() || val.is_empty() {
                out!("usage: alias NAME=COMMAND\n");
            } else {
                alias_set(name, val);
            }
        }
        None => out!("usage: alias NAME=COMMAND\n"),
    }
}

/// Run one line: handles pipes (`cmd1 | cmd2 ...`, up to 4 stages) by writing each
/// stage's output to a temp file and giving that path to the next stage.
// ---------- v4.0.0: fb — framebuffer graphics (GUI ka pehla layer) ----------

fn cmd_fb(arg: Option<&str>, arg2: Option<&str>, arg3: Option<&str>, arg4: Option<&str>, arg5: Option<&str>, arg6: Option<&str>, arg7: Option<&str>, arg8: Option<&str>, line: &str) {
    let sub = arg.unwrap_or("info");
    if sub == "info" {
        // report the framebuffer device even if open fails
        let mut b = [0u8; 64];
        let n = read_file("/sys/class/graphics/fb0/virtual_size", &mut b);
        if n > 0 {
            out!("fb0 virtual_size: {}", core::str::from_utf8(&b[..n as usize]).unwrap_or(""));
        }
        let n2 = read_file("/sys/class/graphics/fb0/bits_per_pixel", &mut b);
        if n2 > 0 {
            out!("fb0 bits_per_pixel: {}\n", core::str::from_utf8(&b[..n2 as usize]).unwrap_or("").trim());
        }
        if unsafe { crate::fb::fb_open() } {
            out!("fb: {}x{} bpp {} stride {} ({} bytes)\n", unsafe { crate::fb::FB_W }, unsafe { crate::fb::FB_H }, unsafe { crate::fb::FB_BPP }, unsafe { crate::fb::FB_STRIDE }, unsafe { crate::fb::FB_LEN });
        } else {
            out!("fb: cannot open /dev/fb0 — koi framebuffer nahi. VirtualBox me GRUB menu se\n");
            out!("    'VirtualBox / safe graphics 1280x800' entry chuno (nomodeset + 1280x800 fb)\n");
            set_status(1);
        }
        return;
    }
    if !unsafe { crate::fb::fb_open() } {
        out!("fb: cannot open /dev/fb0\n");
        set_status(1);
        return;
    }
    if sub == "clear" {
        let r = arg2.and_then(|v| v.parse::<u8>().ok()).unwrap_or(0);
        let g = arg3.and_then(|v| v.parse::<u8>().ok()).unwrap_or(0);
        let b = arg4.and_then(|v| v.parse::<u8>().ok()).unwrap_or(0);
        unsafe { crate::fb::fb_fill(r, g, b) };
        out!("fb: cleared to {} {} {}\n", r, g, b);
        return;
    }
    if sub == "rect" {
        let x = arg2.and_then(|v| v.parse::<u32>().ok()).unwrap_or(0);
        let y = arg3.and_then(|v| v.parse::<u32>().ok()).unwrap_or(0);
        let w = arg4.and_then(|v| v.parse::<u32>().ok()).unwrap_or(0);
        let h = arg5.and_then(|v| v.parse::<u32>().ok()).unwrap_or(0);
        let r = arg6.and_then(|v| v.parse::<u8>().ok()).unwrap_or(255);
        let g = arg7.and_then(|v| v.parse::<u8>().ok()).unwrap_or(255);
        let b = arg8.and_then(|v| v.parse::<u8>().ok()).unwrap_or(255);
        unsafe { crate::fb::fb_rect(x, y, w, h, r, g, b) };
        return;
    }
    if sub == "text" || sub == "btext" {
        let x = arg2.and_then(|v| v.parse::<u32>().ok()).unwrap_or(0);
        let y = arg3.and_then(|v| v.parse::<u32>().ok()).unwrap_or(0);
        // the text is everything after the 4th token: "fb text X Y <TEXT>"
        let b = line.as_bytes();
        let mut pos = 0usize;
        let mut n = 0;
        while n < 4 && pos < b.len() {
            while pos < b.len() && b[pos] == b' ' {
                pos += 1;
            }
            while pos < b.len() && b[pos] != b' ' {
                pos += 1;
            }
            n += 1;
        }
        let t = line[pos..].trim();
        let scale = if sub == "btext" { 2 } else { 1 };
        unsafe { crate::fb::fb_text(x, y, t, scale, 240, 240, 255) };
        return;
    }
    if sub == "logo" {
        let x = arg2.and_then(|v| v.parse::<u32>().ok()).unwrap_or(0);
        let y = arg3.and_then(|v| v.parse::<u32>().ok()).unwrap_or(0);
        let sc = arg4.and_then(|v| v.parse::<u32>().ok()).unwrap_or(2);
        if unsafe { crate::fb::fb_ppm(x, y, sc, "/usr/share/zikos/logo.ppm") } {
            out!("fb: logo drawn at {},{} (x{})\n", x, y, sc);
        } else {
            out!("fb: logo not found at /usr/share/zikos/logo.ppm\n");
            set_status(1);
        }
        return;
    }
    if sub == "gui" {
        unsafe { crate::fb::fb_gui() };
        out!("fb: desktop drawn ({}x{})\n", unsafe { crate::fb::FB_W }, unsafe { crate::fb::FB_H });
        return;
    }
    out!("fb — framebuffer graphics\n");
    out!("  fb info                    framebuffer size/bpp\n");
    out!("  fb clear R G B             fill the screen\n");
    out!("  fb rect X Y W H R G B      filled rectangle\n");
    out!("  fb text X Y TEXT           draw text (8x8 font)\n");
    out!("  fb btext X Y TEXT          draw text 2x\n");
    out!("  fb logo X Y [SCALE]        draw the ZikriyonOS logo\n");
    out!("  fb gui                     draw the ZikriyonOS desktop demo\n");
}

// ---------- v3.0.0: zos — ZikriyonOS ka apna package manager (apt nahi) ----------
//
// Repo: /zos/repo/<name>/meta (name:, version:, desc:) + bin/*.zik files.
// Install: /zos/repo/<name>/bin/<f> -> /usr/bin/<f>, list in /var/lib/zos/installed/<name>.
// Installed commands: run_simple me unknown command -> /usr/bin/<cmd>.zik (source).

fn zos_meta_field<'a>(meta: &'a str, key: &str) -> &'a str {
    for line in meta.lines() {
        if let Some(rest) = line.strip_prefix(key) {
            return rest.trim();
        }
    }
    ""
}

fn zos_read_meta(name: &str, out: &mut [u8]) -> usize {
    let mut p = PathBuf::from("/zos/repo/");
    p.push(name);
    p.push("/meta");
    let n = read_file(p.as_str(), out);
    if n < 0 {
        0
    } else {
        n as usize
    }
}

fn zos_installed(name: &str) -> bool {
    let mut p = PathBuf::from("/var/lib/zos/installed/");
    p.push(name);
    let fd = unsafe { openat(p.as_ptr(), O_RDONLY, 0) };
    if fd >= 0 {
        unsafe { close(fd) };
        true
    } else {
        false
    }
}

fn cmd_zos(arg: Option<&str>, arg2: Option<&str>) {
    let sub = arg.unwrap_or("help");
    if sub == "list" || sub == "search" {
        let mut p = PathBuf::from("/zos/repo");
        let fd = unsafe { openat(p.as_ptr(), O_RDONLY | O_DIRECTORY, 0) };
        if fd < 0 {
            out!("zos: no package repo at /zos/repo\n");
            set_status(1);
            return;
        }
        out!("  NAME        VERSION  STATUS    DESCRIPTION\n");
        let mut buf = [0u8; 4096];
        let mut count = 0;
        loop {
            let n = unsafe { getdents64(fd, buf.as_mut_ptr(), buf.len()) };
            if n <= 0 {
                break;
            }
            let mut off = 0usize;
            while off < n as usize {
                let reclen = u16::from_le_bytes([buf[off + 16], buf[off + 17]]) as usize;
                let name_ptr = &buf[off + 19..off + reclen];
                let mut nl = 0;
                while nl < name_ptr.len() && name_ptr[nl] != 0 {
                    nl += 1;
                }
                if let Ok(name) = core::str::from_utf8(&name_ptr[..nl]) {
                    if name != "." && name != ".." {
                        let mut mb = [0u8; 512];
                        let mn = zos_read_meta(name, &mut mb);
                        let meta = core::str::from_utf8(&mb[..mn]).unwrap_or("");
                        let desc = zos_meta_field(meta, "desc:");
                        if sub == "search" {
                            let needle = arg2.unwrap_or("");
                            if !needle.is_empty() && !desc.contains(needle) && !name.contains(needle) {
                                off += reclen;
                                continue;
                            }
                        }
                        let ver = zos_meta_field(meta, "version:");
                        let st = if zos_installed(name) { "installed" } else { "-" };
                        out!("  {:10}  {:7}  {:9} {}\n", name, ver, st, desc);
                        count += 1;
                    }
                }
                off += reclen;
            }
        }
        unsafe { close(fd) };
        if count == 0 {
            out!("zos: no packages found\n");
        }
        out!("{} package(s). Use: zos install NAME\n", count);
        return;
    }
    if sub == "info" {
        let name = match arg2 {
            Some(n) => n,
            None => {
                out!("usage: zos info NAME\n");
                return;
            }
        };
        let mut mb = [0u8; 512];
        let mn = zos_read_meta(name, &mut mb);
        if mn == 0 {
            out!("zos: package {} not found\n", name);
            set_status(1);
            return;
        }
        let meta = core::str::from_utf8(&mb[..mn]).unwrap_or("");
        out!("Name:    {}\n", name);
        out!("Version: {}\n", zos_meta_field(meta, "version:"));
        out!("Desc:    {}\n", zos_meta_field(meta, "desc:"));
        out!("Status:  {}\n", if zos_installed(name) { "installed" } else { "not installed" });
        out!("Repo:    /zos/repo/{}/bin\n", name);
        return;
    }
    if sub == "install" {
        let name = match arg2 {
            Some(n) => n,
            None => {
                out!("usage: zos install NAME\n");
                return;
            }
        };
        let mut mb = [0u8; 512];
        let mn = zos_read_meta(name, &mut mb);
        if mn == 0 {
            out!("zos: package {} not found (try: zos list)\n", name);
            set_status(1);
            return;
        }
        let mut bdir = PathBuf::from("/zos/repo/");
        bdir.push(name);
        bdir.push("/bin");
        let bfd = unsafe { openat(bdir.as_ptr(), O_RDONLY | O_DIRECTORY, 0) };
        if bfd < 0 {
            out!("zos: package {} has no bin/\n", name);
            set_status(1);
            return;
        }
        let mut buf = [0u8; 4096];
        let mut files = 0;
        let mut list = [0u8; 1024];
        let mut llen = 0usize;
        loop {
            let n = unsafe { getdents64(bfd, buf.as_mut_ptr(), buf.len()) };
            if n <= 0 {
                break;
            }
            let mut off = 0usize;
            while off < n as usize {
                let reclen = u16::from_le_bytes([buf[off + 16], buf[off + 17]]) as usize;
                let name_ptr = &buf[off + 19..off + reclen];
                let mut nl = 0;
                while nl < name_ptr.len() && name_ptr[nl] != 0 {
                    nl += 1;
                }
                if let Ok(f) = core::str::from_utf8(&name_ptr[..nl]) {
                    if f != "." && f != ".." {
                        let mut src = PathBuf::from("/zos/repo/");
                        src.push(name);
                        src.push("/bin/");
                        src.push(f);
                        let mut dst = PathBuf::from("/usr/bin/");
                        dst.push(f);
                        let c = copy_one(src.as_str(), dst.as_str());
                        if c >= 0 {
                            files += 1;
                            out!("  installed /usr/bin/{} ({} bytes)\n", f, c);
                            for &b in dst.as_str().as_bytes() {
                                if llen + 1 < list.len() {
                                    list[llen] = b;
                                    llen += 1;
                                }
                            }
                            if llen + 1 < list.len() {
                                list[llen] = b'\n';
                                llen += 1;
                            }
                        } else {
                            out!("  zos: {}: error {}\n", f, -c);
                        }
                    }
                }
                off += reclen;
            }
        }
        unsafe { close(bfd) };
        let mut mk = PathBuf::from("/var/lib/zos/installed");
        unsafe {
            mkdir(mk.as_ptr(), 0o755);
        }
        let mut ip = PathBuf::from("/var/lib/zos/installed/");
        ip.push(name);
        let ifd = unsafe { openat(ip.as_ptr(), O_WRONLY | O_CREAT | O_TRUNC, 0o644) };
        if ifd >= 0 {
            unsafe {
                write(ifd, list.as_ptr(), llen);
                close(ifd);
            }
        }
        out!("zos: installed {} ({} file(s))\n", name, files);
        out!("zos: run it by name, e.g. '{}' (a .zik script in /usr/bin)\n", name);
        return;
    }
    if sub == "remove" {
        let name = match arg2 {
            Some(n) => n,
            None => {
                out!("usage: zos remove NAME\n");
                return;
            }
        };
        let mut ip = PathBuf::from("/var/lib/zos/installed/");
        ip.push(name);
        let mut lb = [0u8; 1024];
        let ln = read_file(ip.as_str(), &mut lb);
        if ln <= 0 {
            out!("zos: {} is not installed\n", name);
            set_status(1);
            return;
        }
        let text = core::str::from_utf8(&lb[..ln as usize]).unwrap_or("");
        let mut removed = 0;
        for line in text.lines() {
            let t = line.trim();
            if t.is_empty() {
                continue;
            }
            let p = PathBuf::from(t);
            if unsafe { unlink(p.as_ptr()) } == 0 {
                removed += 1;
                out!("  removed {}\n", t);
            }
        }
        unsafe {
            unlink(ip.as_ptr());
        }
        out!("zos: removed {} ({} file(s))\n", name, removed);
        return;
    }
    if sub == "installed" {
        let mut p = PathBuf::from("/var/lib/zos/installed");
        let fd = unsafe { openat(p.as_ptr(), O_RDONLY | O_DIRECTORY, 0) };
        if fd < 0 {
            out!("zos: no packages installed yet\n");
            return;
        }
        let mut buf = [0u8; 4096];
        let mut count = 0;
        loop {
            let n = unsafe { getdents64(fd, buf.as_mut_ptr(), buf.len()) };
            if n <= 0 {
                break;
            }
            let mut off = 0usize;
            while off < n as usize {
                let reclen = u16::from_le_bytes([buf[off + 16], buf[off + 17]]) as usize;
                let name_ptr = &buf[off + 19..off + reclen];
                let mut nl = 0;
                while nl < name_ptr.len() && name_ptr[nl] != 0 {
                    nl += 1;
                }
                if let Ok(name) = core::str::from_utf8(&name_ptr[..nl]) {
                    if name != "." && name != ".." {
                        out!("{}\n", name);
                        count += 1;
                    }
                }
                off += reclen;
            }
        }
        unsafe { close(fd) };
        out!("{} installed package(s)\n", count);
        return;
    }
    // help
    out!("zos — ZikriyonOS package manager\n");
    out!("  zos list              list packages in /zos/repo\n");
    out!("  zos search TEXT       search name/description\n");
    out!("  zos info NAME         package details\n");
    out!("  zos install NAME      install a package into /usr/bin\n");
    out!("  zos installed         list installed packages\n");
    out!("  zos remove NAME       remove an installed package\n");
    out!("packages are .zik scripts: after install, run them by name (e.g. 'hello')\n");
}

// ---------- v5.5.0: setup — first-boot setup wizard ----------

fn write_text(path: &str, text: &str) -> bool {
    let p = resolve(path);
    let fd = unsafe { openat(p.as_ptr(), O_WRONLY | O_CREAT | O_TRUNC, 0o644) };
    if fd < 0 {
        return false;
    }
    let b = text.as_bytes();
    let mut off = 0usize;
    while off < b.len() {
        let w = unsafe { write(fd, b.as_ptr().add(off), b.len() - off) };
        if w <= 0 {
            break;
        }
        off += w as usize;
    }
    unsafe { close(fd) };
    true
}

/// `setup` — first-boot setup wizard: hostname, timezone, gui autostart, ZikDM login.
fn cmd_setup() {
    out!("ZikriyonOS first-boot setup\n");
    out!("(Enter = default, Ctrl+C = cancel)\n\n");

    // 1) hostname
    let u = uname();
    let cur_host = cstr(&u.nodename);
    out!("Hostname [{}]: ", cur_host);
    let mut lb = [0u8; 128];
    let mut newhost = [0u8; 64];
    let mut nh_len = 0usize;
    match read_line(&mut lb) {
        Some(n) => {
            let t = core::str::from_utf8(&lb[..n]).unwrap_or("").trim();
            if !t.is_empty() && t.len() < 64 {
                newhost[..t.len()].copy_from_slice(t.as_bytes());
                nh_len = t.len();
            }
        }
        None => return,
    }
    if nh_len > 0 {
        let name = core::str::from_utf8(&newhost[..nh_len]).unwrap_or("");
        let mut cmd = [0u8; 80];
        cmd[..9].copy_from_slice(b"hostname ");
        cmd[9..9 + nh_len].copy_from_slice(name.as_bytes());
        run(core::str::from_utf8(&cmd[..9 + nh_len]).unwrap_or("hostname"));
    }
    out!("hostname: {}\n\n", if nh_len > 0 { core::str::from_utf8(&newhost[..nh_len]).unwrap_or("") } else { cur_host });

    // 2) timezone
    out!("Timezone:\n");
    out!("  1) +05:30 (IST)   2) +00:00 (UTC)   3) +03:00   4) +09:00   5) -05:00\n");
    out!("Choose [1]: ");
    let mut tb = [0u8; 64];
    let tz = match read_line(&mut tb) {
        Some(n) => {
            let t = core::str::from_utf8(&tb[..n]).unwrap_or("").trim();
            match t {
                "2" => "+00:00",
                "3" => "+03:00",
                "4" => "+09:00",
                "5" => "-05:00",
                "1" | "" => "+05:30",
                other => {
                    // accept a raw offset like +05:30
                    if other.len() >= 5 && (other.starts_with('+') || other.starts_with('-')) {
                        let mut tmp = [0u8; 16];
                        tmp[..other.len()].copy_from_slice(other.as_bytes());
                        tmp[other.len()] = b'\n';
                        write_text("/etc/timezone", core::str::from_utf8(&tmp[..other.len() + 1]).unwrap_or("+05:30\n"));
                        out!("timezone: {}\n\n", other);
                        setup_rest();
                        return;
                    }
                    "+05:30"
                }
            }
        }
        None => return,
    };
    write_text("/etc/timezone", tz);
    write_text("/etc/timezone", tz);
    out!("timezone: {}\n\n", tz);
    setup_rest();
}

/// The y/N questions of the setup wizard (gui autostart, ZikDM login).
fn setup_rest() {
    // 3) gui autostart
    out!("Start the desktop (ZikD) at boot? [y/N]: ");
    let mut b = [0u8; 32];
    let gui_on = match read_line(&mut b) {
        Some(n) => {
            let t = core::str::from_utf8(&b[..n]).unwrap_or("").trim();
            t.eq_ignore_ascii_case("y") || t.eq_ignore_ascii_case("yes")
        }
        None => return,
    };
    if gui_on {
        write_text("/etc/autogui", "");
        out!("  gui autostart: on (/etc/autogui)\n");
    } else {
        unsafe { unlink(b"/etc/autogui\0".as_ptr()) };
        out!("  gui autostart: off\n");
    }

    // 4) ZikDM login screen
    out!("Show the ZikDM login screen before the desktop? [y/N]: ");
    let mut b2 = [0u8; 32];
    let dm_on = match read_line(&mut b2) {
        Some(n) => {
            let t = core::str::from_utf8(&b2[..n]).unwrap_or("").trim();
            t.eq_ignore_ascii_case("y") || t.eq_ignore_ascii_case("yes")
        }
        None => return,
    };
    if dm_on {
        write_text("/etc/zikdm", "");
        out!("  ZikDM login: on (/etc/zikdm)\n");
    } else {
        unsafe { unlink(b"/etc/zikdm\0".as_ptr()) };
        out!("  ZikDM login: off\n");
    }
    out!("\nsetup done.\n");
    out!("Tip: mount a disk at /mnt and run 'persist' to keep these settings across reboots.\n");
}

// ---------- v2.1.0: ziktest — built-in self test (one command, all checks) ----------

fn zt_read(path: &str, out: &mut [u8]) -> usize {
    let n = read_file(path, out);
    if n < 0 {
        0
    } else {
        n as usize
    }
}

fn zt_contains(path: &str, needle: &str) -> bool {
    let mut b = [0u8; 2048];
    let n = zt_read(path, &mut b);
    core::str::from_utf8(&b[..n]).unwrap_or("").contains(needle)
}

fn zt_exists(path: &str) -> bool {
    let p = PathBuf::from(path);
    let fd = unsafe { openat(p.as_ptr(), O_RDONLY, 0) };
    if fd >= 0 {
        unsafe { close(fd) };
        true
    } else {
        false
    }
}

fn zt_check(name: &str, ok: bool, pass: &mut u32, fail: &mut u32) {
    if ok {
        *pass += 1;
        out!("PASS  {}\n", name);
    } else {
        *fail += 1;
        out!("FAIL  {}\n", name);
    }
}

/// `ziktest` — runs the built-in self test suite (files, pipes, control flow, users,
/// text tools, system info) and prints PASS/FAIL + a summary.
fn cmd_ziktest() {
    let mut pass = 0u32;
    let mut fail = 0u32;
    out!("ZikriyonOS self test\n");
    run("mkdir -p /tmp/zt");

    run("uname > /tmp/zt/uname.txt");
    zt_check("uname (7.3.11-ZIKOS)", zt_contains("/tmp/zt/uname.txt", "ZIKOS"), &mut pass, &mut fail);
    zt_check("os-release (ZikriyonOS)", zt_contains("/etc/os-release", "ZikriyonOS"), &mut pass, &mut fail);
    zt_check("whoami", cur_user() == "zikriyon", &mut pass, &mut fail);

    run("echo hello > /tmp/zt/a.txt");
    zt_check("echo > file", zt_contains("/tmp/zt/a.txt", "hello"), &mut pass, &mut fail);
    run("cp /tmp/zt/a.txt /tmp/zt/b.txt");
    zt_check("cp", zt_exists("/tmp/zt/b.txt"), &mut pass, &mut fail);
    run("mv /tmp/zt/b.txt /tmp/zt/c.txt");
    zt_check("mv", zt_exists("/tmp/zt/c.txt") && !zt_exists("/tmp/zt/b.txt"), &mut pass, &mut fail);
    run("rm /tmp/zt/c.txt");
    zt_check("rm", !zt_exists("/tmp/zt/c.txt"), &mut pass, &mut fail);

    run("mkdir -p /tmp/zt/d/e");
    zt_check("mkdir -p", zt_exists("/tmp/zt/d/e"), &mut pass, &mut fail);
    run("ls /tmp/zt/*.txt > /tmp/zt/ls.txt");
    zt_check("ls glob", zt_contains("/tmp/zt/ls.txt", "a.txt"), &mut pass, &mut fail);
    run("find *.txt /tmp/zt > /tmp/zt/find.txt");
    zt_check("find", zt_contains("/tmp/zt/find.txt", "a.txt"), &mut pass, &mut fail);
    run("ls -l /tmp/zt > /tmp/zt/lsl.txt");
    zt_check("ls -l", zt_contains("/tmp/zt/lsl.txt", "-rw"), &mut pass, &mut fail);
    run("ls -R /etc > /tmp/zt/lsr.txt");
    zt_check("ls -R", zt_contains("/tmp/zt/lsr.txt", "os-release"), &mut pass, &mut fail);

    run("grep ZikriyonOS /etc/os-release > /tmp/zt/g.txt");
    zt_check("grep", zt_contains("/tmp/zt/g.txt", "ZikriyonOS"), &mut pass, &mut fail);
    run("wc /tmp/zt/a.txt > /tmp/zt/w.txt");
    zt_check("wc", zt_contains("/tmp/zt/w.txt", "1 1 6"), &mut pass, &mut fail);
    run("head -n 1 /etc/os-release > /tmp/zt/h.txt");
    zt_check("head", zt_contains("/tmp/zt/h.txt", "NAME="), &mut pass, &mut fail);
    run("tail -n 1 /etc/os-release > /tmp/zt/t.txt");
    zt_check("tail", zt_contains("/tmp/zt/t.txt", "KERNEL_NAME"), &mut pass, &mut fail);

    run("cat /etc/os-release | grep NAME > /tmp/zt/p.txt");
    zt_check("pipe (|)", zt_contains("/tmp/zt/p.txt", "PRETTY_NAME"), &mut pass, &mut fail);
    run("for x in a b; do echo it $x; done > /tmp/zt/for.txt");
    zt_check("for loop", zt_contains("/tmp/zt/for.txt", "it b"), &mut pass, &mut fail);
    run("if true; then echo yes > /tmp/zt/if.txt; fi");
    zt_check("if true", zt_contains("/tmp/zt/if.txt", "yes"), &mut pass, &mut fail);
    run("if false; then echo no > /tmp/zt/if2.txt; else echo ok > /tmp/zt/if2.txt; fi");
    zt_check("if false / else", zt_contains("/tmp/zt/if2.txt", "ok"), &mut pass, &mut fail);
    run("set ZT hello");
    run("echo $ZT > /tmp/zt/v.txt");
    zt_check("shell variable $ZT", zt_contains("/tmp/zt/v.txt", "hello"), &mut pass, &mut fail);
    run("alias zhi=echo hello");
    run("zhi > /tmp/zt/al.txt");
    zt_check("alias", zt_contains("/tmp/zt/al.txt", "hello"), &mut pass, &mut fail);
    run("unset ZT");
    run("unalias zhi");

    run("date -u > /tmp/zt/date.txt");
    zt_check("date -u", zt_contains("/tmp/zt/date.txt", "UTC"), &mut pass, &mut fail);
    run("man ls > /tmp/zt/man.txt");
    zt_check("man ls", zt_contains("/tmp/zt/man.txt", "list directory"), &mut pass, &mut fail);
    run("zikfetch > /tmp/zt/zf.txt");
    zt_check("zikfetch", zt_contains("/tmp/zt/zf.txt", "ZikriyonOS"), &mut pass, &mut fail);
    run("stat /etc/os-release > /tmp/zt/st.txt");
    zt_check("stat", zt_contains("/tmp/zt/st.txt", "Mode:"), &mut pass, &mut fail);
    run("chmod 600 /tmp/zt/a.txt");
    run("stat /tmp/zt/a.txt > /tmp/zt/st2.txt");
    zt_check("chmod 600", zt_contains("/tmp/zt/st2.txt", "rw-------"), &mut pass, &mut fail);
    run("free > /tmp/zt/free.txt");
    zt_check("free", zt_contains("/tmp/zt/free.txt", "Mem:"), &mut pass, &mut fail);
    run("df > /tmp/zt/df.txt");
    zt_check("df", zt_contains("/tmp/zt/df.txt", "/"), &mut pass, &mut fail);
    run("log ziktest ok");
    zt_check("log", zt_contains("/var/log/zikos.log", "ziktest ok"), &mut pass, &mut fail);
    run("echo hello | grep hello > /tmp/zt/pp.txt");
    zt_check("echo | grep", zt_contains("/tmp/zt/pp.txt", "hello"), &mut pass, &mut fail);
    run("rm -r /tmp/zt");

    out!("ziktest: {} passed, {} failed\n", pass, fail);
    if fail > 0 {
        set_status(1);
    }
}

// ---------- v1.22.0: polish — timezone, log, clean shutdown, man ----------

/// Read the UTC offset from /etc/timezone ("+05:30" / "-03:00") -> seconds (default 0).
fn tz_offset_secs() -> i64 {
    let mut b = [0u8; 64];
    let n = read_file("/etc/timezone", &mut b);
    if n <= 0 {
        return 0;
    }
    let s = core::str::from_utf8(&b[..n as usize]).unwrap_or("").trim();
    let s = s.lines().next().unwrap_or("").trim();
    let (sign, rest) = if let Some(r) = s.strip_prefix('+') {
        (1i64, r)
    } else if let Some(r) = s.strip_prefix('-') {
        (-1i64, r)
    } else {
        return 0;
    };
    let mut it = rest.split(':');
    let hh: i64 = it.next().unwrap_or("0").parse().unwrap_or(0);
    let mm: i64 = it.next().unwrap_or("0").parse().unwrap_or(0);
    sign * (hh * 3600 + mm * 60)
}

fn print_time(t: i64, label: &str) {
    let days = t.div_euclid(86400);
    let secs = t.rem_euclid(86400);
    let (y, mo, d) = civil_from_days(days);
    out!(
        "{:04}-{:02}-{:02} {:02}:{:02}:{:02} {}\n",
        y, mo, d, secs / 3600, (secs % 3600) / 60, secs % 60, label
    );
}

/// `date [-u]` — local time from /etc/timezone, or UTC with -u.
fn cmd_date_tz(arg: Option<&str>) {
    let t = unsafe { realtime_secs() };
    if arg == Some("-u") {
        print_time(t, "UTC");
        return;
    }
    let off = tz_offset_secs();
    if off == 0 {
        print_time(t, "UTC");
    } else {
        print_time(t + off, "local");
    }
}

/// Append a line to /var/log/zikos.log (creates the file if needed).
fn log_line(msg: &str) {
    let t = unsafe { realtime_secs() };
    let days = t.div_euclid(86400);
    let secs = t.rem_euclid(86400);
    let (y, mo, d) = civil_from_days(days);
    let fd = unsafe { openat(b"/var/log/zikos.log\0".as_ptr(), O_WRONLY | O_CREAT | O_APPEND, 0o644) };
    if fd < 0 {
        return;
    }
    let mut line = [0u8; 256];
    let mut n = 0usize;
    let mut push = |s: &str, n: &mut usize| {
        for &c in s.as_bytes() {
            if *n + 1 < line.len() {
                line[*n] = c;
                *n += 1;
            }
        }
    };
    // date + time (no format! in no_std -> build with a small helper)
    let mut tmp = [0u8; 32];
    let mut k = 0usize;
    push_num(&mut tmp, &mut k, y as u32, 4);
    tmp[k] = b'-';
    k += 1;
    push_num(&mut tmp, &mut k, mo, 2);
    tmp[k] = b'-';
    k += 1;
    push_num(&mut tmp, &mut k, d, 2);
    tmp[k] = b' ';
    k += 1;
    push_num(&mut tmp, &mut k, (secs / 3600) as u32, 2);
    tmp[k] = b':';
    k += 1;
    push_num(&mut tmp, &mut k, ((secs % 3600) / 60) as u32, 2);
    tmp[k] = b':';
    k += 1;
    push_num(&mut tmp, &mut k, (secs % 60) as u32, 2);
    push(core::str::from_utf8(&tmp[..k]).unwrap_or(""), &mut n);
    push(" ", &mut n);
    push(msg, &mut n);
    push("\n", &mut n);
    let mut off = 0usize;
    while off < n {
        let w = unsafe { write(fd, line.as_ptr().add(off), n - off) };
        if w <= 0 {
            break;
        }
        off += w as usize;
    }
    unsafe { close(fd) };
}

/// Zero-padded decimal (width 2 or 4) into TMP.
fn push_num(tmp: &mut [u8], k: &mut usize, v: u32, width: usize) {
    let mut d = [b'0'; 8];
    let mut x = v;
    let mut i = width;
    while i > 0 {
        i -= 1;
        d[i] = b'0' + (x % 10) as u8;
        x /= 10;
    }
    for j in 0..width {
        if *k < tmp.len() - 1 {
            tmp[*k] = d[j];
            *k += 1;
        }
    }
}

/// `log MESSAGE...` — append a message to /var/log/zikos.log; `log` prints the log.
fn cmd_log(arg: Option<&str>, line: &str) {
    let rest = line.strip_prefix("log").unwrap_or("").trim();
    if rest.is_empty() {
        let mut b = [0u8; 2048];
        let n = read_file("/var/log/zikos.log", &mut b);
        if n <= 0 {
            out!("log: /var/log/zikos.log is empty\n");
            return;
        }
        out!("{}", core::str::from_utf8(&b[..n as usize]).unwrap_or(""));
        return;
    }
    let _ = arg;
    log_line(rest);
    out!("log: wrote '{}'\n", rest);
}

/// Unmount every /mnt-style mount before poweroff/reboot (clean shutdown).
fn umount_all() {
    for m in ["/mnt"] {
        if is_mounted(m) {
            let p = PathBuf::from(m);
            unsafe {
                umount2(p.as_ptr(), 0);
            }
        }
    }
}

/// `man CMD` — one-line description of a builtin.
const MAN_PAGES: [(&str, &str); 54] = [
    ("ls", "list directory contents (-l long, -R recursive, glob * and ?)"),
    ("cat", "print a file"),
    ("cp", "copy a file (-r: a directory tree)"),
    ("mv", "rename or move a file"),
    ("rm", "remove a file or directory (-r: whole tree)"),
    ("mkdir", "create a directory (-p: parents too)"),
    ("touch", "create an empty file"),
    ("chmod", "change permissions (octal mode)"),
    ("stat", "file details: mode, size, inode, mtime"),
    ("df", "filesystem usage (statfs per mount point)"),
    ("mount", "mount DEV DIR [fstype], or list /proc/mounts"),
    ("umount", "unmount a filesystem"),
    ("mkfs", "write FAT16 (default) or ext2 on a block device"),
    ("install", "install ZikriyonOS on a disk (FAT16 + /boot + UEFI loader)"),
    ("netinfo", "list network interfaces (/sys/class/net)"),
    ("ifconfig", "configure IPv4 on an interface and bring it up"),
    ("dhcp", "DHCP client: DISCOVER/OFFER/REQUEST/ACK, set IPv4"),
    ("ping", "ICMP echo (raw socket)"),
    ("nslookup", "DNS A lookup over UDP (/etc/resolv.conf)"),
    ("wget", "HTTP/1.0 GET over TCP -> file or stdout"),
    ("date", "show time (local from /etc/timezone; -u for UTC; -s EPOCH to set)"),
    ("hwclock", "show the RTC time, -s sets the system clock from it"),
    ("uptime", "show uptime from /proc/uptime"),
    ("free", "memory usage (/proc/meminfo)"),
    ("ps", "list processes from /proc"),
    ("dmesg", "kernel ring buffer"),
    ("lsblk", "list block devices (/sys/block)"),
    ("uname", "kernel name/release/version/machine"),
    ("hostname", "show or set the hostname"),
    ("echo", "print text (> FILE redirects)"),
    ("sleep", "pause for N seconds"),
    ("head", "first N lines of a file"),
    ("tail", "last N lines of a file"),
    ("wc", "count lines, words, bytes"),
    ("grep", "print lines that contain a pattern"),
    ("find", "find files by name (glob)"),
    ("edit", "tiny line editor (. saves, :w writes, :p prints, :q quits)"),
    ("keymap", "spacebar dual-role keymap (spacehold/copy/cut/paste)"),
    ("set", "set a shell variable (use $NAME)"),
    ("alias", "define an alias (NAME=CMD)"),
    ("source", "run a script file"),
    ("true", "set exit status 0"),
    ("false", "set exit status 1"),
    ("whoami", "current user"),
    ("id", "uid/gid of the current user"),
    ("users", "users in /etc/passwd"),
    ("login", "log in as a user"),
    ("su", "switch user"),
    ("passwd", "change your password"),
    ("persist", "save /etc to the disk at /mnt (loads next boot)"),
    ("restore", "copy /mnt/etc back into /etc"),
    ("log", "append a message to /var/log/zikos.log, or show it"),
    ("zikfetch", "ZikriyonOS system info"),
    ("reboot", "reboot the machine (clean)"),
];

fn cmd_man(arg: Option<&str>) {
    let a = match arg {
        Some(a) => a,
        None => {
            out!("usage: man COMMAND\n");
            return;
        }
    };
    for (n, d) in MAN_PAGES.iter() {
        if *n == a {
            out!("{} — {}\n", n, d);
            return;
        }
    }
    out!("man: no manual entry for {}\n", a);
    set_status(1);
}

// ---------- v1.21.0: persistence — boot-time disk mount, persistent /etc ----------

/// Call F for every block device name in /sys/block (skips loop*, sr*, ram*, zram*).
fn for_each_block(mut f: impl FnMut(&str)) {
    let fd = unsafe { openat(b"/sys/block\0".as_ptr(), O_RDONLY | O_DIRECTORY, 0) };
    if fd < 0 {
        return;
    }
    let mut buf = [0u8; 4096];
    loop {
        let n = unsafe { getdents64(fd, buf.as_mut_ptr(), buf.len()) };
        if n <= 0 {
            break;
        }
        let mut off = 0usize;
        while off < n as usize {
            let reclen = u16::from_le_bytes([buf[off + 16], buf[off + 17]]) as usize;
            let name_ptr = &buf[off + 19..off + reclen];
            let mut nl = 0;
            while nl < name_ptr.len() && name_ptr[nl] != 0 {
                nl += 1;
            }
            if let Ok(name) = core::str::from_utf8(&name_ptr[..nl]) {
                if name != "." && name != ".." && !name.starts_with("loop") && !name.starts_with("sr") && !name.starts_with("ram") && !name.starts_with("zram") {
                    f(name);
                }
            }
            off += reclen;
        }
    }
    unsafe {
        close(fd);
    }
}

fn is_mounted(mnt: &str) -> bool {
    let mut buf = [0u8; 8192];
    let n = read_file("/proc/mounts", &mut buf);
    if n <= 0 {
        return false;
    }
    let text = core::str::from_utf8(&buf[..n as usize]).unwrap_or("");
    for line in text.lines() {
        let mut it = line.split_whitespace();
        let _dev = it.next();
        if it.next() == Some(mnt) {
            return true;
        }
    }
    false
}

/// Mount /dev/NAME on /mnt, trying ext4 then vfat. Returns true on success.
fn try_mount_mnt(name: &str) -> bool {
    let mut dev = PathBuf::from("/dev/");
    dev.push(name);
    let mnt = PathBuf::from("/mnt");
    for fst in ["ext4", "vfat"] {
        let mut fb = [0u8; 8];
        let b = fst.as_bytes();
        let mut i = 0;
        while i < b.len() && i < 7 {
            fb[i] = b[i];
            i += 1;
        }
        fb[i] = 0;
        let r = unsafe { mount(dev.as_ptr(), mnt.as_ptr(), fb.as_ptr(), 0, core::ptr::null()) };
        if r == 0 {
            return true;
        }
    }
    false
}

/// Read a file from the persistent disk and copy it to /etc (boot-time restore).
fn restore_etc_file(name: &str) {
    let mut src = PathBuf::from("/mnt/etc/");
    src.push(name);
    let mut dst = PathBuf::from("/etc/");
    dst.push(name);
    let n = copy_one(src.as_str(), dst.as_str());
    if n >= 0 {
        out!("zik-init: restored /etc/{} from disk ({} bytes)\n", name, n);
    }
}

/// Called by zik-init after /etc/zikrc: find the first disk that mounts at /mnt and
/// load the persistent /etc from it (passwd, zikrc).
pub fn boot_persist() {
    if is_mounted("/mnt") {
        return;
    }
    let mut mounted_name = [0u8; 16];
    let mut mlen = 0usize;
    for_each_block(|name| {
        if mlen == 0 && try_mount_mnt(name) {
            let b = name.as_bytes();
            let n = if b.len() > 15 { 15 } else { b.len() };
            mounted_name[..n].copy_from_slice(&b[..n]);
            mlen = n;
        }
    });
    if mlen == 0 {
        return;
    }
    let dev = core::str::from_utf8(&mounted_name[..mlen]).unwrap_or("?");
    out!("zik-init: persistent disk /dev/{} mounted at /mnt\n", dev);
    // restore /etc files that exist on the disk
    let mut chk = PathBuf::from("/mnt/etc/passwd");
    let mut b = [0u8; 8];
    let f = unsafe { openat(chk.as_ptr(), O_RDONLY, 0) };
    if f >= 0 {
        unsafe { close(f) };
        restore_etc_file("passwd");
    }
    {
        let mut ap = PathBuf::from("/mnt/etc/autogui");
        let afd = unsafe { openat(ap.as_ptr(), O_RDONLY, 0) };
        if afd >= 0 {
            unsafe { close(afd) };
            restore_etc_file("autogui");
        }
    }
    {
        let mut dp = PathBuf::from("/mnt/etc/zikdm");
        let dfd = unsafe { openat(dp.as_ptr(), O_RDONLY, 0) };
        if dfd >= 0 {
            unsafe { close(dfd) };
            restore_etc_file("zikdm");
        }
    }
    {
        let mut tp = PathBuf::from("/mnt/etc/timezone");
        let tfd = unsafe { openat(tp.as_ptr(), O_RDONLY, 0) };
        if tfd >= 0 {
            unsafe { close(tfd) };
            restore_etc_file("timezone");
        }
    }
    let _ = &mut b;
    // run the disk's zikrc (if present) after the initramfs one
    let mut z = PathBuf::from("/mnt/etc/zikrc");
    let mut zb = [0u8; 2048];
    let zn = read_file(z.as_str(), &mut zb);
    if zn > 0 {
        let text = core::str::from_utf8(&zb[..zn as usize]).unwrap_or("");
        for line in text.lines() {
            let l = line.trim();
            if l.is_empty() || l.starts_with('#') {
                continue;
            }
            run(l);
        }
        out!("zik-init: ran /mnt/etc/zikrc from disk\n");
    }
}

/// `persist` — copy /etc (passwd, zikrc, resolv.conf) to the mounted disk at /mnt/etc.
fn cmd_persist() {
    if !is_mounted("/mnt") {
        out!("persist: /mnt is not mounted — mount a disk first (e.g. mount /dev/vda /mnt)\n");
        set_status(1);
        return;
    }
    let e = PathBuf::from("/mnt/etc");
    unsafe {
        mkdir(e.as_ptr(), 0o755);
    }
    let files = ["passwd", "zikrc", "resolv.conf", "timezone", "autogui", "zikdm"];
    let mut ok = 0;
    for f in files {
        let mut src = PathBuf::from("/etc/");
        src.push(f);
        let mut dst = PathBuf::from("/mnt/etc/");
        dst.push(f);
        let n = copy_one(src.as_str(), dst.as_str());
        if n >= 0 {
            ok += 1;
            out!("  saved /etc/{} -> /mnt/etc/{} ({} bytes)\n", f, f, n);
        } else {
            out!("  persist: /etc/{}: error {}\n", f, -n);
        }
    }
    unsafe {
        sync();
    }
    out!("persist: {} files saved to /mnt/etc — they load on the next boot\n", ok);
}

/// `restore` — copy /mnt/etc files back into /etc now.
fn cmd_restore() {
    if !is_mounted("/mnt") {
        out!("restore: /mnt is not mounted\n");
        set_status(1);
        return;
    }
    for f in ["passwd", "zikrc", "resolv.conf", "timezone", "autogui", "zikdm"] {
        restore_etc_file(f);
    }
}

// ---------- v1.20.0: users — /etc/passwd, login, su, passwd, whoami, id ----------

static mut CURRENT_USER: [u8; 32] = [0; 32];
static mut CURRENT_USER_LEN: usize = 0;

fn cur_user() -> &'static str {
    unsafe {
        if CURRENT_USER_LEN == 0 {
            return "zikriyon";
        }
        core::str::from_utf8(&CURRENT_USER[..CURRENT_USER_LEN]).unwrap_or("zikriyon")
    }
}

fn set_cur_user(name: &str) {
    unsafe {
        let b = name.as_bytes();
        let n = if b.len() > 31 { 31 } else { b.len() };
        CURRENT_USER[..n].copy_from_slice(&b[..n]);
        CURRENT_USER_LEN = n;
    }
}

/// FNV-1a 64-bit — simple password hash (not a secure KDF; a real crypt comes later).
fn fnv1a(s: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for &b in s {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

fn hash_pw(pw: &str) -> u64 {
    fnv1a(pw.as_bytes())
}

/// Read a password from the console without echoing it.
fn read_pw(buf: &mut [u8]) -> usize {
    let mut n = 0usize;
    loop {
        let infd = unsafe { wait_input() };
        let mut c = [0u8; 1];
        let r = unsafe { read(infd, c.as_mut_ptr(), 1) };
        if r <= 0 {
            break;
        }
        if c[0] == b'\n' || c[0] == b'\r' {
            break;
        }
        if c[0] == 0x7f || c[0] == 0x08 {
            if n > 0 {
                n -= 1;
            }
            continue;
        }
        if n + 1 < buf.len() {
            buf[n] = c[0];
            n += 1;
        }
    }
    put("\n");
    n
}

/// Look up a user in /etc/passwd; returns (hash, uid, gid, home) or None.
fn passwd_lookup(name: &str) -> Option<(u64, u32, u32, [u8; 32], usize)> {
    let mut buf = [0u8; 2048];
    let n = read_file("/etc/passwd", &mut buf);
    if n <= 0 {
        return None;
    }
    let text = core::str::from_utf8(&buf[..n as usize]).unwrap_or("");
    for line in text.lines() {
        let l = line.trim();
        if l.is_empty() || l.starts_with('#') {
            continue;
        }
        let mut it = l.split(':');
        let u = it.next().unwrap_or("");
        if u != name {
            continue;
        }
        let hash_s = it.next().unwrap_or("0");
        let uid: u32 = it.next().unwrap_or("1000").parse().unwrap_or(1000);
        let gid: u32 = it.next().unwrap_or("1000").parse().unwrap_or(1000);
        let home = it.next().unwrap_or("/root");
        let hash = u64::from_str_radix(hash_s, 16).unwrap_or(0);
        let mut hb = [0u8; 32];
        let hbn = if home.len() > 31 { 31 } else { home.len() };
        hb[..hbn].copy_from_slice(&home.as_bytes()[..hbn]);
        return Some((hash, uid, gid, hb, hbn));
    }
    None
}


/// ZikDM: check USER's password against /etc/passwd (FNV-1a hash).
pub fn passwd_check(user: &str, pw: &str) -> bool {
    match passwd_lookup(user) {
        Some(e) => hash_pw(pw) == e.0,
        None => false,
    }
}

/// ZikDM: switch the shell's current user after a successful login.
pub fn login_as(user: &str) -> bool {
    if passwd_lookup(user).is_some() {
        set_cur_user(user);
        true
    } else {
        false
    }
}

/// First user name in /etc/passwd (for the ZikDM login screen default).
pub fn first_user(buf: &mut [u8]) -> usize {
    let mut b = [0u8; 2048];
    let n = read_file("/etc/passwd", &mut b);
    if n <= 0 {
        return 0;
    }
    let text = core::str::from_utf8(&b[..n as usize]).unwrap_or("");
    for line in text.lines() {
        let l = line.trim();
        if l.is_empty() || l.starts_with('#') {
            continue;
        }
        if let Some(u) = l.split(':').next() {
            let m = if u.len() < buf.len() { u.len() } else { buf.len() };
            buf[..m].copy_from_slice(&u.as_bytes()[..m]);
            return m;
        }
    }
    0
}

fn cmd_whoami() {
    out!("{}\n", cur_user());
}

fn cmd_id() {
    let u = cur_user();
    let (uid, gid) = match passwd_lookup(u) {
        Some((_, uid, gid, _, _)) => (uid, gid),
        None => (1000, 1000),
    };
    out!("uid={}({}) gid={}({})\n", uid, u, gid, u);
}

fn cmd_users() {
    let mut buf = [0u8; 2048];
    let n = read_file("/etc/passwd", &mut buf);
    if n <= 0 {
        out!("users: cannot read /etc/passwd: error {}\n", -n);
        return;
    }
    let text = core::str::from_utf8(&buf[..n as usize]).unwrap_or("");
    for line in text.lines() {
        let l = line.trim();
        if l.is_empty() || l.starts_with('#') {
            continue;
        }
        if let Some(u) = l.split(':').next() {
            out!("{}\n", u);
        }
    }
}

/// `login [USER]` — ask for the user name (if not given) and the password.
fn cmd_login(arg: Option<&str>) {
    let mut name_buf = [0u8; 32];
    let name: &str;
    if let Some(a) = arg {
        name = a;
    } else {
        put("login: ");
        let mut lb = [0u8; 64];
        let k = match read_line(&mut lb) {
            Some(k) => k,
            None => return,
        };
        let t = core::str::from_utf8(&lb[..k]).unwrap_or("").trim();
        let nb = t.as_bytes();
        let m = if nb.len() > 31 { 31 } else { nb.len() };
        name_buf[..m].copy_from_slice(&nb[..m]);
        name = core::str::from_utf8(&name_buf[..m]).unwrap_or("");
    }
    if name.is_empty() {
        return;
    }
    let entry = match passwd_lookup(name) {
        Some(e) => e,
        None => {
            out!("login: unknown user {}\n", name);
            set_status(1);
            return;
        }
    };
    put("Password: ");
    let mut pb = [0u8; 64];
    let pn = read_pw(&mut pb);
    let pw = core::str::from_utf8(&pb[..pn]).unwrap_or("");
    if hash_pw(pw) != entry.0 {
        out!("login: incorrect password\n");
        set_status(1);
        return;
    }
    set_cur_user(name);
    out!("Welcome, {} — ZikriyonOS\n", name);
}

/// `su USER` — switch user after checking that user's password.
fn cmd_su(arg: Option<&str>) {
    let name = match arg {
        Some(a) => a,
        None => "root",
    };
    let entry = match passwd_lookup(name) {
        Some(e) => e,
        None => {
            out!("su: unknown user {}\n", name);
            set_status(1);
            return;
        }
    };
    put("Password: ");
    let mut pb = [0u8; 64];
    let pn = read_pw(&mut pb);
    let pw = core::str::from_utf8(&pb[..pn]).unwrap_or("");
    if hash_pw(pw) != entry.0 {
        out!("su: incorrect password\n");
        set_status(1);
        return;
    }
    set_cur_user(name);
    out!("now user: {}\n", name);
}

fn push_u32(tmp: &mut [u8], k: &mut usize, v: u32) {
    let mut d = [0u8; 10];
    let mut n = 0usize;
    let mut x = v;
    if x == 0 {
        d[0] = b'0';
        n = 1;
    } else {
        while x > 0 {
            d[n] = b'0' + (x % 10) as u8;
            x /= 10;
            n += 1;
        }
    }
    let mut i = 0;
    while i < n {
        if *k < tmp.len() - 1 {
            tmp[*k] = d[n - 1 - i];
            *k += 1;
        }
        i += 1;
    }
}

/// `passwd` — change the current user's password (rewrites /etc/passwd).
fn cmd_passwd() {
    let me = cur_user();
    let entry = match passwd_lookup(me) {
        Some(e) => e,
        None => {
            out!("passwd: {} not in /etc/passwd\n", me);
            set_status(1);
            return;
        }
    };
    put("Current password: ");
    let mut pb = [0u8; 64];
    let pn = read_pw(&mut pb);
    let pw = core::str::from_utf8(&pb[..pn]).unwrap_or("");
    if hash_pw(pw) != entry.0 {
        out!("passwd: incorrect password\n");
        set_status(1);
        return;
    }
    put("New password: ");
    let mut nb = [0u8; 64];
    let nn = read_pw(&mut nb);
    if nn == 0 {
        out!("passwd: empty password not allowed\n");
        set_status(1);
        return;
    }
    put("Retype new password: ");
    let mut rb = [0u8; 64];
    let rn = read_pw(&mut rb);
    if rb[..rn] != nb[..nn] {
        out!("passwd: passwords do not match\n");
        set_status(1);
        return;
    }
    let newpw = core::str::from_utf8(&nb[..nn]).unwrap_or("");
    // rewrite the matching line in /etc/passwd
    let mut buf = [0u8; 2048];
    let n = read_file("/etc/passwd", &mut buf);
    if n <= 0 {
        out!("passwd: cannot read /etc/passwd\n");
        set_status(1);
        return;
    }
    let text = core::str::from_utf8(&buf[..n as usize]).unwrap_or("");
    let mut outb = [0u8; 2048];
    let mut on = 0usize;
    for line in text.lines() {
        let mut newline = [0u8; 160];
        let mut nl_len = 0usize;
        let mut matched = false;
        {
            let mut it = line.split(':');
            if it.next().unwrap_or("") == me {
                matched = true;
            }
        }
        let s = if matched {
            // name:hash:uid:gid:home
            let mut tmp = [0u8; 160];
            let mut k = 0usize;
            let hx = hash_pw(newpw);
            let pre = me.as_bytes();
            let mut i = 0;
            while i < pre.len() && k < 60 {
                tmp[k] = pre[i];
                k += 1;
                i += 1;
            }
            tmp[k] = b':';
            k += 1;
            // hex hash, 16 chars
            let hex = b"0123456789abcdef";
            let mut sh = 60i32;
            while sh >= 0 {
                tmp[k] = hex[((hx >> sh) & 0xf) as usize];
                k += 1;
                sh -= 4;
            }
            tmp[k] = b':';
            k += 1;
            push_u32(&mut tmp, &mut k, entry.1);
            tmp[k] = b':';
            k += 1;
            push_u32(&mut tmp, &mut k, entry.2);
            tmp[k] = b':';
            k += 1;
            for &c in &entry.3[..entry.4] {
                if k < 150 {
                    tmp[k] = c;
                    k += 1;
                }
            }
            nl_len = k;
            newline[..k].copy_from_slice(&tmp[..k]);
            core::str::from_utf8(&newline[..k]).unwrap_or(line)
        } else {
            line
        };
        for &c in s.as_bytes() {
            if on + 1 < outb.len() {
                outb[on] = c;
                on += 1;
            }
        }
        if on + 1 < outb.len() {
            outb[on] = b'\n';
            on += 1;
        }
    }
    let p = PathBuf::from("/etc/passwd");
    let fd = unsafe { openat(p.as_ptr(), O_WRONLY | O_CREAT | O_TRUNC, 0o644) };
    if fd < 0 {
        out!("passwd: cannot write /etc/passwd: error {}\n", -fd);
        set_status(1);
        return;
    }
    let mut off = 0usize;
    while off < on {
        let w = unsafe { write(fd, outb.as_ptr().add(off), on - off) };
        if w <= 0 {
            break;
        }
        off += w as usize;
    }
    unsafe { close(fd) };
    out!("passwd: password updated for {}\n", me);
}

// ---------- v1.19.0: shell control flow — for / if / ; / $? / source ----------

static mut LAST_STATUS: i32 = 0;

pub fn set_status(v: i32) {
    unsafe {
        LAST_STATUS = v;
    }
}

fn status_str() -> &'static str {
    static mut STBUF: [u8; 8] = [0; 8];
    unsafe {
        let v = LAST_STATUS;
        let neg = v < 0;
        let mut u = if neg { -v } else { v } as u32;
        let mut tmp = [0u8; 8];
        let mut n = 0usize;
        if u == 0 {
            tmp[0] = b'0';
            n = 1;
        } else {
            while u > 0 {
                tmp[n] = b'0' + (u % 10) as u8;
                u /= 10;
                n += 1;
            }
        }
        let mut k = 0usize;
        if neg {
            STBUF[0] = b'-';
            k = 1;
        }
        let mut i = 0usize;
        while i < n {
            STBUF[k + i] = tmp[n - 1 - i];
            i += 1;
        }
        core::str::from_utf8(&STBUF[..k + n]).unwrap_or("0")
    }
}

/// `for NAME in WORD ...; do BODY; done`
fn run_for(line: &str) {
    let rest = line[3..].trim();
    let inpos = match rest.find(" in ") {
        Some(i) => i,
        None => {
            out!("for: usage: for NAME in WORDS; do CMD; done\n");
            return;
        }
    };
    let name = rest[..inpos].trim();
    let after = &rest[inpos + 4..];
    let (words, body) = match after.find("; do") {
        Some(i) => (&after[..i], after[i + 4..].trim()),
        None => match after.find(";do") {
            Some(i) => (&after[..i], after[i + 3..].trim()),
            None => {
                out!("for: expected '; do'\n");
                return;
            }
        },
    };
    let body = body.strip_suffix("done").unwrap_or(body).trim();
    let body = body.strip_suffix(';').unwrap_or(body).trim();
    if name.is_empty() {
        out!("for: missing variable name\n");
        return;
    }
    for w in words.split_whitespace() {
        var_set(name, w);
        run(body);
    }
}

/// `if COND; then BODY; else BODY; fi`
fn run_if(line: &str) {
    let rest = line[2..].trim();
    let thenpos = match rest.find("; then") {
        Some(i) => i,
        None => {
            out!("if: usage: if CMD; then CMD; [else CMD;] fi\n");
            return;
        }
    };
    let cond = rest[..thenpos].trim();
    let after = rest[thenpos + 6..].trim();
    let (tpart, epart) = match after.find("; else") {
        Some(i) => (&after[..i], Some(after[i + 6..].trim())),
        None => (after, None),
    };
    let tpart = tpart.strip_suffix("; fi").unwrap_or(tpart);
    let tpart = tpart.strip_suffix("fi").unwrap_or(tpart).trim();
    let tpart = tpart.strip_suffix(';').unwrap_or(tpart).trim();
    let epart = epart.map(|e| e.strip_suffix("fi").unwrap_or(e).trim());
    let epart = epart.map(|e| e.strip_suffix(';').unwrap_or(e).trim());
    run(cond);
    let st = unsafe { LAST_STATUS };
    if st == 0 {
        if !tpart.is_empty() {
            run(tpart);
        }
    } else if let Some(e) = epart {
        if !e.is_empty() {
            run(e);
        }
    }
}

/// `source FILE` — run the lines of a script file (comments and blank lines skipped).
fn cmd_source(arg: Option<&str>) {
    let f = match arg {
        Some(a) => a,
        None => {
            out!("usage: source FILE\n");
            return;
        }
    };
    let p = resolve(f);
    let mut buf = [0u8; 4096];
    let n = read_file(p.as_str(), &mut buf);
    if n <= 0 {
        out!("source: {}: error {}\n", f, -n);
        set_status(1);
        return;
    }
    let text = core::str::from_utf8(&buf[..n as usize]).unwrap_or("");
    for line in text.lines() {
        let l = line.trim();
        if l.is_empty() || l.starts_with('#') {
            continue;
        }
        run(l);
    }
}


/// Run a command line with its output redirected into PATH (used by the ZikD terminal
/// window to show the result of a command).
pub fn run_capture(line: &str, path: &str) -> isize {
    let p = resolve(path);
    let fd = unsafe { openat(p.as_ptr(), O_WRONLY | O_CREAT | O_TRUNC, 0o644) };
    if fd < 0 {
        return -1;
    }
    unsafe {
        REDIR_FD = fd;
    }
    run(line);
    unsafe {
        REDIR_FD = -1;
        close(fd);
    }
    0
}

pub fn run(line: &str) {
    let line = line.trim();
    if line.is_empty() {
        return;
    }
    // control flow first (their bodies may contain ';' and pipes)
    if line.starts_with("for ") || line.starts_with("if ") {
        // a trailing "> FILE" after done/fi redirects the whole block
        if let Some(pos) = line.rfind('>') {
            let before = line[..pos].trim();
            let target = line[pos + 1..].trim();
            if !target.is_empty() && (before.ends_with("done") || before.ends_with("fi")) {
                let p = resolve(target);
                let fd = unsafe { openat(p.as_ptr(), O_WRONLY | O_CREAT | O_TRUNC, 0o644) };
                if fd < 0 {
                    out!("zik-sh: cannot create {}: error {}\n", target, -fd);
                    return;
                }
                unsafe {
                    REDIR_FD = fd;
                }
                run(before);
                unsafe {
                    REDIR_FD = -1;
                    close(fd);
                }
                return;
            }
        }
        if line.starts_with("for ") {
            run_for(line);
        } else {
            run_if(line);
        }
        return;
    }
    // `a; b; c` — run the commands one after another
    if line.contains(';') {
        for part in line.split(';') {
            run(part);
        }
        return;
    }
    // 1) expand $NAME variables
    let mut eb = [0u8; 1024];
    let en = expand_vars(line, &mut eb);
    let expanded = core::str::from_utf8(&eb[..en]).unwrap_or(line);
    // 2) alias on the first word
    let mut it = expanded.splitn(2, ' ');
    let first = it.next().unwrap_or("");
    let rest = it.next().unwrap_or("").trim();
    if let Some(val) = alias_get(first) {
        unsafe {
            if ALIAS_DEPTH > 4 {
                out!("zik-sh: alias loop for '{}'\n", first);
                return;
            }
            ALIAS_DEPTH += 1;
        }
        let mut ab = [0u8; 1024];
        let mut n = 0usize;
        for &c in val.as_bytes() {
            if n < 900 {
                ab[n] = c;
                n += 1;
            }
        }
        if !rest.is_empty() {
            if n < 900 {
                ab[n] = b' ';
                n += 1;
            }
            for &c in rest.as_bytes() {
                if n < 1020 {
                    ab[n] = c;
                    n += 1;
                }
            }
        }
        let nl = core::str::from_utf8(&ab[..n]).unwrap_or("");
        run(nl);
        unsafe {
            ALIAS_DEPTH -= 1;
        }
        return;
    }
    if expanded.contains('|') {
        run_pipe(expanded);
        return;
    }
    run_simple(expanded);
}

fn run_pipe(line: &str) {
    let mut segs: [&str; 4] = [""; 4];
    let mut count = 0usize;
    let mut s = line;
    loop {
        match s.find('|') {
            Some(p) if count < 3 => {
                segs[count] = s[..p].trim();
                count += 1;
                s = &s[p + 1..];
            }
            _ => {
                segs[count] = s.trim();
                count += 1;
                break;
            }
        }
    }
    if count < 2 {
        out!("zik-sh: syntax error near '|'\n");
        return;
    }
    let names = ["/tmp/.zikpipe0", "/tmp/.zikpipe1", "/tmp/.zikpipe2"];
    let mut prev: i32 = -1;
    let mut i = 0usize;
    while i < count {
        let seg = segs[i];
        if seg.is_empty() {
            out!("zik-sh: syntax error near '|'\n");
            break;
        }
        // command = segment + (input temp path from the previous stage).
        // If the segment has a "> FILE" redirect, the input path goes before the '>'.
        let mut cmd = [0u8; 512];
        let mut n = 0usize;
        let mut redir_at = 0usize; // where the '>' starts (0 = none)
        if prev >= 0 {
            if let Some(gpos) = seg.find('>') {
                redir_at = gpos;
            }
        }
        if prev >= 0 && redir_at > 0 {
            let left = seg[..redir_at].trim_end();
            for &c in left.as_bytes() {
                if n < 450 {
                    cmd[n] = c;
                    n += 1;
                }
            }
            cmd[n] = b' ';
            n += 1;
            for &c in names[prev as usize].as_bytes() {
                if n < 470 {
                    cmd[n] = c;
                    n += 1;
                }
            }
            for &c in seg[redir_at..].as_bytes() {
                if n < 510 {
                    cmd[n] = c;
                    n += 1;
                }
            }
        } else {
            for &c in seg.as_bytes() {
                if n < 500 {
                    cmd[n] = c;
                    n += 1;
                }
            }
            if prev >= 0 {
                cmd[n] = b' ';
                n += 1;
                for &c in names[prev as usize].as_bytes() {
                    if n < 510 {
                        cmd[n] = c;
                        n += 1;
                    }
                }
            }
        }
        let cmd_s = core::str::from_utf8(&cmd[..n]).unwrap_or("");
        let last = i + 1 == count;
        if last {
            run_simple(cmd_s);
            break;
        }
        let tp = PathBuf::from(names[i]);
        let fd = unsafe { openat(tp.as_ptr(), O_WRONLY | O_CREAT | O_TRUNC, 0o644) };
        if fd < 0 {
            out!("zik-sh: cannot create pipe temp file: error {}\n", -fd);
            break;
        }
        unsafe {
            REDIR_FD = fd;
        }
        run_simple(cmd_s);
        unsafe {
            REDIR_FD = -1;
            close(fd);
        }
        prev = i as i32;
        i += 1;
    }
    // clean up the temp files
    let mut j = 0usize;
    while j + 1 < count {
        let tp = PathBuf::from(names[j]);
        unsafe {
            unlink(tp.as_ptr());
        }
        j += 1;
    }
}

fn run_simple(line: &str) {
    let line = line.trim();
    if line.is_empty() {
        return;
    }
    set_status(0);
    // simple output redirection:  cmd ... > FILE
    if let Some(pos) = line.find('>') {
        let left = line[..pos].trim();
        let target = line[pos + 1..].trim();
        if !target.is_empty() {
            let p = resolve(target);
            let fd = unsafe { openat(p.as_ptr(), O_WRONLY | O_CREAT | O_TRUNC, 0o644) };
            if fd < 0 {
                out!("zik-sh: cannot create {}: error {}\n", target, -fd);
                return;
            }
            unsafe {
                REDIR_FD = fd;
            }
            run(left);
            unsafe {
                REDIR_FD = -1;
                close(fd);
            }
            return;
        }
    }
    let mut parts = line.split_whitespace();
    let cmd = parts.next().unwrap_or("");
    let arg = parts.next();
    let arg2 = parts.next();
    let arg3 = parts.next();
    let arg4 = parts.next();
    let arg5 = parts.next();
    let arg6 = parts.next();
    let arg7 = parts.next();
    let arg8 = parts.next();
    match cmd {
        "help" => cmd_help(),
        "clear" => put("\x1b[2J\x1b[H"),
        "uname" => cmd_uname(),
        "hostname" => cmd_hostname(arg),
        "ls" => cmd_ls(arg, arg2),
        "cat" => cmd_cat(arg),
        "echo" => {
            let rest = line.strip_prefix("echo").unwrap_or("").trim_start();
            out!("{}\n", rest);
        }
        "pwd" => cmd_pwd(),
        "cd" => cmd_cd(arg),
        "mkdir" => cmd_mkdir(arg, arg2),
        "rm" => cmd_rm(arg, arg2),
        "mount" => {
            if arg.is_some() {
                cmd_mount_op(arg, arg2, arg3)
            } else {
                cmd_mount()
            }
        }
        "umount" => cmd_umount(arg),
        "chmod" => cmd_chmod(arg, arg2),
        "stat" => cmd_stat(arg),
        "df" => cmd_df(),
        "sync" => cmd_sync(),
        "touch" => cmd_touch(arg),
        "cp" => cmd_cp(arg, arg2, arg3),
        "mv" => cmd_mv(arg, arg2),
        "mkfs" => cmd_mkfs(arg, arg2),
        "install" => cmd_install(arg, arg2),
        "free" => cmd_free(),
        "dmesg" => cmd_dmesg(),
        "ps" => cmd_ps(),
        "lsblk" => cmd_lsblk(),
        "uptime" => cmd_uptime(),
        "date" => {
            if arg == Some("-s") {
                match arg2 {
                    Some(e) => cmd_date_set(e),
                    None => out!("usage: date -s EPOCH\n"),
                }
            } else {
                cmd_date_tz(arg)
            }
        }
        "hwclock" => cmd_hwclock(arg),
        "head" => cmd_head(arg, arg2, arg3),
        "tail" => cmd_tail(arg, arg2, arg3),
        "wc" => cmd_wc(arg),
        "grep" => cmd_grep(arg, arg2),
        "sleep" => cmd_sleep(arg),
        "keymap" => cmd_keymap(arg, arg2),
        "netinfo" => cmd_netinfo(),
        "ifconfig" => cmd_ifconfig(arg, arg2, arg3),
        "ping" => cmd_ping(arg, arg2),
        "nslookup" => cmd_nslookup(arg, arg2),
        "dhcp" => cmd_dhcp(arg),
        "wget" => cmd_wget(arg, arg2),
        "zinkyte" => cmd_zinkyte(arg, arg2),
        "true" => set_status(0),
        "false" => set_status(1),
        "source" => cmd_source(arg),
        "whoami" => cmd_whoami(),
        "id" => cmd_id(),
        "users" => cmd_users(),
        "login" => cmd_login(arg),
        "su" => cmd_su(arg),
        "passwd" => cmd_passwd(),
        "persist" => cmd_persist(),
        "restore" => cmd_restore(),
        "log" => cmd_log(arg, line),
        "man" => cmd_man(arg),
        "ziktest" => cmd_ziktest(),
        "zos" => cmd_zos(arg, arg2),
        "fb" => cmd_fb(arg, arg2, arg3, arg4, arg5, arg6, arg7, arg8, line),
        "gui" => {
            if arg == Some("on") {
                let fd = unsafe { openat(b"/etc/autogui\0".as_ptr(), O_WRONLY | O_CREAT | O_TRUNC, 0o644) };
                if fd >= 0 {
                    unsafe { close(fd) };
                    out!("gui: autostart ON — ZikD starts at boot (/etc/autogui)\n");
                } else {
                    out!("gui: cannot write /etc/autogui\n");
                    set_status(1);
                }
            } else if arg == Some("off") {
                unsafe { unlink(b"/etc/autogui\0".as_ptr()) };
                out!("gui: autostart OFF\n");
            } else {
                // ZikDM: login screen first when /etc/zikdm exists
                let dm = unsafe { openat(b"/etc/zikdm\0".as_ptr(), O_RDONLY, 0) };
                if dm >= 0 {
                    unsafe { close(dm) };
                    if !crate::wm::login_screen() {
                        out!("ZikDM: login cancelled\n");
                        set_status(1);
                        return;
                    }
                }
                out!("ZikD: display server starting (ZikWM / Noor) — Tab focus, arrows move, q/Esc quit\n");
                crate::wm::gui_run();
                out!("ZikD: display server stopped\n");
            }
        }
        "setup" => cmd_setup(),
        "splash" => crate::wm::splash(),
        "zikdm" => {
            if arg == Some("on") {
                let fd = unsafe { openat(b"/etc/zikdm\0".as_ptr(), O_WRONLY | O_CREAT | O_TRUNC, 0o644) };
                if fd >= 0 {
                    unsafe { close(fd) };
                    out!("ZikDM: login screen ON — gui / boot pe user + password poochega (/etc/zikdm)\n");
                } else {
                    out!("zikdm: cannot write /etc/zikdm\n");
                    set_status(1);
                }
            } else if arg == Some("off") {
                unsafe { unlink(b"/etc/zikdm\0".as_ptr()) };
                out!("ZikDM: login screen OFF\n");
            } else {
                out!("zikdm on|off — ZikDM login screen before the ZikD desktop\n");
            }
        }
        "zikfetch" => cmd_zikfetch(),
        "find" => cmd_find(arg, arg2),
        "edit" => cmd_edit(arg),
        "set" => {
            let rest = line.strip_prefix("set").unwrap_or("").trim();
            cmd_set_line(rest)
        }
        "alias" => {
            let rest = line.strip_prefix("alias").unwrap_or("").trim();
            cmd_alias_line(rest)
        }
        "unset" => {
            if let Some(n) = arg {
                var_unset(n);
            }
        }
        "unalias" => {
            if let Some(n) = arg {
                alias_unset(n);
            }
        }
        "reboot" => cmd_reboot(),
        "poweroff" => cmd_poweroff(),
        "suspend" => cmd_suspend(),
        "exit" => {
            out!("zik-sh: exiting — halting ZikriyonOS\n");
            halt();
        }
        other => {
            // installed zos packages are .zik scripts in /usr/bin
            let mut p = PathBuf::from("/usr/bin/");
            p.push(other);
            p.push(".zik");
            let fd = unsafe { openat(p.as_ptr(), O_RDONLY, 0) };
            if fd >= 0 {
                unsafe { close(fd) };
                let path = p.as_str();
                let mut pb = [0u8; 256];
                let n = if path.len() < 255 { path.len() } else { 255 };
                pb[..n].copy_from_slice(&path.as_bytes()[..n]);
                let s = core::str::from_utf8(&pb[..n]).unwrap_or("");
                cmd_source(Some(s));
            } else {
                out!("zik-sh: {}: command not found (try 'help' or 'zos list')\n", other);
                set_status(1);
            }
        }
    }
}
