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
static mut IN_FDS: [isize; 2] = [0, -1];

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
pub fn read_line(buf: &mut [u8]) -> Option<usize> {
    let mut len = 0usize;
    let mut c = [0u8; 1];
    let mut read_errors = 0u32;
    loop {
        let infd = unsafe { wait_input() };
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
        if c[0] == b'\n' || c[0] == b'\r' {
            return Some(len);
        }
        if c[0] == 0x7f || c[0] == 0x08 {
            // backspace
            if len > 0 {
                len -= 1;
                put("\x08 \x08");
            }
            continue;
        }
        if len + 1 < buf.len() {
            buf[len] = c[0];
            len += 1;
            let s = [c[0]];
            if let Ok(t) = core::str::from_utf8(&s) {
                put(t);
            }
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
    out!("  ls [dir]          list directory contents\n");
    out!("  cat FILE          print a file\n");
    out!("  echo ...          print arguments\n");
    out!("  pwd               print working directory\n");
    out!("  cd [dir]          change directory\n");
    out!("  mkdir DIR         create a directory\n");
    out!("  rm PATH           remove a file or empty directory\n");
    out!("  touch FILE        create an empty file (or update it)\n");
    out!("  cp SRC DST        copy a file\n");
    out!("  mv SRC DST        rename / move a file\n");
    out!("  mkfs DEVICE       write a FAT16 filesystem on a block device\n");
    out!("  mount             list mounted filesystems (/proc/mounts)\n");
    out!("  mount DEV DIR [fs]  mount a filesystem (default vfat)\n");
    out!("  umount DIR        unmount a filesystem\n");
    out!("  free              show memory usage (/proc/meminfo)\n");
    out!("  dmesg             show the kernel ring buffer\n");
    out!("  ps                list running processes from /proc\n");
    out!("  lsblk             list block devices (/sys/block)\n");
    out!("  uptime            show uptime from /proc/uptime\n");
    out!("  date              print the current UTC date and time\n");
    out!("  sleep SECONDS     pause for a number of seconds\n");
    out!("  reboot            reboot the machine\n");
    out!("  poweroff          power off the machine\n");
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
        return;
    }
    unsafe {
        close(fd);
    }
}

fn cmd_cp(src: Option<&str>, dst: Option<&str>) {
    let (s, d) = match (src, dst) {
        (Some(s), Some(d)) => (s, d),
        _ => {
            out!("usage: cp SRC DST\n");
            return;
        }
    };
    let ps = resolve(s);
    let pd = resolve(d);
    let fi = unsafe { openat(ps.as_ptr(), O_RDONLY, 0) };
    if fi < 0 {
        out!("cp: {}: error {}\n", s, -fi);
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
    cmd_cp(Some(s), Some(d));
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

fn cmd_mkfs(arg: Option<&str>) {
    let a = match arg {
        Some(a) => a,
        None => {
            out!("usage: mkfs DEVICE   (writes a FAT16 filesystem, e.g. mkfs /dev/vda)\n");
            return;
        }
    };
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
        return;
    }
    let (spc, fatsz) = match fat16_geometry(total) {
        Some(g) => g,
        None => {
            out!("mkfs: {}: size not supported by FAT16\n", a);
            return;
        }
    };
    let path = PathBuf::from(a);
    let fd = unsafe { openat(path.as_ptr(), O_RDWR, 0) };
    if fd < 0 {
        out!("mkfs: cannot open {}: error {}\n", a, -fd);
        return;
    }

    // --- boot sector ---
    let mut bs = [0u8; 512];
    bs[0] = 0xEB;
    bs[1] = 0x3C;
    bs[2] = 0x90;
    bs[3..11].copy_from_slice(b"ZIKRIYON");
    put16(&mut bs, 11, 512); // bytes per sector
    bs[13] = spc as u8;
    put16(&mut bs, 14, 1); // reserved sectors
    bs[16] = 2; // number of FATs
    put16(&mut bs, 17, 512); // root entries
    put16(&mut bs, 19, if total < 65536 { total as u16 } else { 0 });
    bs[21] = 0xF8; // media
    put16(&mut bs, 22, fatsz as u16);
    put16(&mut bs, 24, 63);
    put16(&mut bs, 26, 255);
    put32(&mut bs, 28, 0);
    put32(&mut bs, 32, total as u32);
    bs[36] = 0x80;
    bs[38] = 0x29;
    put32(&mut bs, 39, 0x5A494B4F); // volume id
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
        pwrite_all(fd, bs.as_ptr(), 512, 0);
        // FAT 1
        pwrite_all(fd, fat0.as_ptr(), 512, 512);
        for i in 1..fatsz as u64 {
            pwrite_all(fd, zeros.as_ptr(), 512, (1 + i) * 512);
        }
        // FAT 2
        let f2 = (1 + fatsz as u64) * 512;
        pwrite_all(fd, fat0.as_ptr(), 512, f2);
        for i in 1..fatsz as u64 {
            pwrite_all(fd, zeros.as_ptr(), 512, f2 + i * 512);
        }
        // root directory (32 sectors = 512 entries)
        let root = (1 + 2 * fatsz as u64) * 512;
        for i in 0..32u64 {
            pwrite_all(fd, zeros.as_ptr(), 512, root + i * 512);
        }
        close(fd);
    }
    out!(
        "mkfs: FAT16 on {} — {} sectors, {} sectors/cluster, FAT {} sectors\n",
        a, total, spc, fatsz
    );
    out!("      mount it with: mount {} /mnt\n", a);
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
fn civil_from_days(z: i64) -> (i64, u32, u32) {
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

fn cmd_ls(arg: Option<&str>) {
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

fn cmd_mkdir(arg: Option<&str>) {
    let a = match arg {
        Some(a) => a,
        None => {
            out!("mkdir: missing operand\n");
            return;
        }
    };
    let p = resolve(a);
    let r = unsafe { mkdir(p.as_ptr(), 0o755) };
    if r < 0 {
        out!("mkdir: {}: error {}\n", a, -r);
    }
}

fn cmd_rm(arg: Option<&str>) {
    let a = match arg {
        Some(a) => a,
        None => {
            out!("rm: missing operand\n");
            return;
        }
    };
    let p = resolve(a);
    let mut r = unsafe { unlink(p.as_ptr()) };
    if r < 0 {
        r = unsafe { rmdir(p.as_ptr()) };
    }
    if r < 0 {
        out!("rm: {}: error {}\n", a, -r);
    }
}

fn cmd_reboot() {
    out!("ZikriyonOS: rebooting...\n");
    unsafe {
        sync();
        reboot(RB_AUTOBOOT);
    }
    loop {
        unsafe { core::arch::asm!("hlt", options(nomem, nostack)) };
    }
}

pub fn cmd_poweroff() {
    out!("ZikriyonOS: powering off...\n");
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

pub fn run(line: &str) {
    let line = line.trim();
    if line.is_empty() {
        return;
    }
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
    match cmd {
        "help" => cmd_help(),
        "clear" => put("\x1b[2J\x1b[H"),
        "uname" => cmd_uname(),
        "hostname" => cmd_hostname(arg),
        "ls" => cmd_ls(arg),
        "cat" => cmd_cat(arg),
        "echo" => {
            let rest = line.strip_prefix("echo").unwrap_or("").trim_start();
            out!("{}\n", rest);
        }
        "pwd" => cmd_pwd(),
        "cd" => cmd_cd(arg),
        "mkdir" => cmd_mkdir(arg),
        "rm" => cmd_rm(arg),
        "mount" => {
            if arg.is_some() {
                cmd_mount_op(arg, arg2, arg3)
            } else {
                cmd_mount()
            }
        }
        "umount" => cmd_umount(arg),
        "touch" => cmd_touch(arg),
        "cp" => cmd_cp(arg, arg2),
        "mv" => cmd_mv(arg, arg2),
        "mkfs" => cmd_mkfs(arg),
        "free" => cmd_free(),
        "dmesg" => cmd_dmesg(),
        "ps" => cmd_ps(),
        "lsblk" => cmd_lsblk(),
        "uptime" => cmd_uptime(),
        "date" => cmd_date(),
        "sleep" => cmd_sleep(arg),
        "reboot" => cmd_reboot(),
        "poweroff" => cmd_poweroff(),
        "exit" => {
            out!("zik-sh: exiting — halting ZikriyonOS\n");
            halt();
        }
        other => out!("zik-sh: {}: command not found (try 'help')\n", other),
    }
}
