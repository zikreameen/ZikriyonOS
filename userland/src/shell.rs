//! zik-sh — the ZikriyonOS built-in shell. No BusyBox, no libc: pure Rust.

use crate::sys::*;
use core::fmt::{self, Write};

pub const PROMPT: &str = "zikriyon@ZIKOS:~$ ";

// ---------- tiny stdout writer ----------

pub struct Out;

impl Write for Out {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        let b = s.as_bytes();
        let mut off = 0;
        while off < b.len() {
            let n = unsafe { write(1, b.as_ptr().add(off), b.len() - off) };
            if n <= 0 {
                break;
            }
            off += n as usize;
        }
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

/// Read one line from stdin (fd 0). Returns None on EOF.
pub fn read_line(buf: &mut [u8]) -> Option<usize> {
    let mut len = 0usize;
    let mut c = [0u8; 1];
    loop {
        let n = unsafe { read(0, c.as_mut_ptr(), 1) };
        if n == 0 {
            if len == 0 {
                return None;
            }
            return Some(len);
        }
        if n < 0 {
            return None;
        }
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

// ---------- builtins ----------

fn cmd_help() {
    out!("ZikriyonOS zik-sh — built-in commands:\n");
    out!("  help      show this help\n");
    out!("  clear     clear the screen\n");
    out!("  uname     print kernel information\n");
    out!("  ls [dir]  list directory contents\n");
    out!("  cat FILE  print a file\n");
    out!("  echo ...  print arguments\n");
    out!("  pwd       print working directory\n");
    out!("  cd [dir]  change directory\n");
    out!("  mkdir DIR create a directory\n");
    out!("  rm PATH   remove a file or empty directory\n");
    out!("  reboot    reboot the machine\n");
    out!("  poweroff  power off the machine\n");
    out!("  exit      stop zik-sh (halts the machine)\n");
}

fn cmd_uname() {
    let u = uname();
    out!("{} {} {} {} {}\n", cstr(&u.sysname), cstr(&u.nodename), cstr(&u.release), cstr(&u.version), cstr(&u.machine));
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
        let mut off = 0usize;
        while off < n as usize {
            let w = unsafe { write(1, buf.as_ptr().add(off), n as usize - off) };
            if w <= 0 {
                break;
            }
            off += w as usize;
        }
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
    let mut parts = line.split_whitespace();
    let cmd = parts.next().unwrap_or("");
    let arg = parts.next();
    match cmd {
        "help" => cmd_help(),
        "clear" => put("\x1b[2J\x1b[H"),
        "uname" => cmd_uname(),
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
        "reboot" => cmd_reboot(),
        "poweroff" => cmd_poweroff(),
        "exit" => {
            out!("zik-sh: exiting — halting ZikriyonOS\n");
            halt();
        }
        other => out!("zik-sh: {}: command not found (try 'help')\n", other),
    }
}
