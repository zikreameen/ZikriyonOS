//! Raw x86_64 Linux syscalls for ZikriyonOS userland.
//! No libc: every call is an inline `syscall` instruction.

use core::arch::asm;

pub const AT_FDCWD: isize = -100;
pub const O_RDONLY: usize = 0;
pub const O_WRONLY: usize = 1;
pub const O_RDWR: usize = 2;
pub const O_CREAT: usize = 0o100;
pub const O_TRUNC: usize = 0o1000;
pub const O_APPEND: usize = 0o2000;
pub const O_NONBLOCK: usize = 0o4000;
pub const O_DIRECTORY: usize = 0o200000;
pub const S_IFMT: u32 = 0o170000;
pub const S_IFDIR: u32 = 0o040000;

#[inline(always)]
unsafe fn syscall6(nr: usize, a1: usize, a2: usize, a3: usize, a4: usize, a5: usize, a6: usize) -> isize {
    let ret: isize;
    asm!(
        "syscall",
        inlateout("rax") nr as isize => ret,
        in("rdi") a1,
        in("rsi") a2,
        in("rdx") a3,
        in("r10") a4,
        in("r8") a5,
        in("r9") a6,
        lateout("rcx") _,
        lateout("r11") _,
        options(nostack)
    );
    ret
}

#[inline(always)]
pub unsafe fn syscall3(nr: usize, a1: usize, a2: usize, a3: usize) -> isize {
    syscall6(nr, a1, a2, a3, 0, 0, 0)
}

#[inline(always)]
pub unsafe fn syscall4(nr: usize, a1: usize, a2: usize, a3: usize, a4: usize) -> isize {
    syscall6(nr, a1, a2, a3, a4, 0, 0)
}

#[inline(always)]
pub unsafe fn syscall5(nr: usize, a1: usize, a2: usize, a3: usize, a4: usize, a5: usize) -> isize {
    syscall6(nr, a1, a2, a3, a4, a5, 0)
}

#[inline(always)]
pub unsafe fn syscall2(nr: usize, a1: usize, a2: usize) -> isize {
    syscall6(nr, a1, a2, 0, 0, 0, 0)
}

#[inline(always)]
pub unsafe fn syscall1(nr: usize, a1: usize) -> isize {
    syscall6(nr, a1, 0, 0, 0, 0, 0)
}

#[inline(always)]
pub unsafe fn syscall0(nr: usize) -> isize {
    syscall6(nr, 0, 0, 0, 0, 0, 0)
}

// ---- syscall numbers (x86_64) ----
pub const SYS_READ: usize = 0;
pub const SYS_WRITE: usize = 1;
pub const SYS_OPENAT: usize = 257;
pub const SYS_CLOSE: usize = 3;
pub const SYS_GETCWD: usize = 79;
pub const SYS_CHDIR: usize = 80;
pub const SYS_MKDIR: usize = 83;
pub const SYS_UNLINK: usize = 87;
pub const SYS_RMDIR: usize = 84;
pub const SYS_UNAME: usize = 63;
pub const SYS_GETDENTS64: usize = 217;
pub const SYS_MOUNT: usize = 165;
pub const SYS_REBOOT: usize = 169;
pub const SYS_NANOSLEEP: usize = 35;
pub const SYS_MKNODAT: usize = 259;
pub const SYS_DUP2: usize = 33;
pub const SYS_FSTAT: usize = 5;
pub const SYS_POLL: usize = 7;
pub const SYS_CLOCK_GETTIME: usize = 228;
pub const SYS_CLOCK_SETTIME: usize = 227;
pub const SYS_STATFS: usize = 137;
pub const SYS_NEWFSTATAT: usize = 262;
pub const SYS_IOCTL: usize = 16;
pub const SYS_MMAP: usize = 9;
pub const SYS_MUNMAP: usize = 11;
pub const SYS_SOCKET: usize = 41;
pub const SYS_CONNECT: usize = 42;
pub const SYS_SENDTO: usize = 44;
pub const SYS_RECVFROM: usize = 45;
pub const SYS_BIND: usize = 49;
pub const SYS_LISTEN: usize = 50;
pub const SYS_GETSOCKOPT: usize = 55;
pub const SYS_SETSOCKOPT: usize = 54;
pub const SYS_FORK: usize = 57;
pub const SYS_EXECVE: usize = 59;
pub const SYS_WAIT4: usize = 61;
pub const SYS_KILL: usize = 62;
pub const SYS_ACCEPT4: usize = 288;
pub const SYS_CLOSE_RANGE: usize = 436;
pub const SYS_CHMOD: usize = 90;
pub const SYS_PWRITE64: usize = 18;
pub const SYS_RENAME: usize = 82;
pub const SYS_LSEEK: usize = 8;
pub const SYS_EXIT_GROUP: usize = 231;
pub const SYS_SYNC: usize = 162;
pub const SYS_GETPID: usize = 39;
pub const SYS_UMOUNT2: usize = 166;
pub const SYS_SETHOSTNAME: usize = 170;
pub const SYS_SYSLOG: usize = 103;

pub unsafe fn write(fd: isize, buf: *const u8, len: usize) -> isize {
    syscall3(SYS_WRITE, fd as usize, buf as usize, len)
}

pub unsafe fn read(fd: isize, buf: *mut u8, len: usize) -> isize {
    syscall3(SYS_READ, fd as usize, buf as usize, len)
}

pub unsafe fn openat(path: *const u8, flags: usize, mode: usize) -> isize {
    syscall6(SYS_OPENAT, AT_FDCWD as usize, path as usize, flags, mode, 0, 0)
}

pub unsafe fn close(fd: isize) -> isize {
    syscall1(SYS_CLOSE, fd as usize)
}

pub unsafe fn chdir(path: *const u8) -> isize {
    syscall1(SYS_CHDIR, path as usize)
}

pub unsafe fn getcwd(buf: *mut u8, len: usize) -> isize {
    syscall2(SYS_GETCWD, buf as usize, len)
}

pub unsafe fn mkdir(path: *const u8, mode: usize) -> isize {
    syscall2(SYS_MKDIR, path as usize, mode)
}

pub unsafe fn unlink(path: *const u8) -> isize {
    syscall1(SYS_UNLINK, path as usize)
}

pub unsafe fn rmdir(path: *const u8) -> isize {
    syscall1(SYS_RMDIR, path as usize)
}

pub unsafe fn getdents64(fd: isize, buf: *mut u8, len: usize) -> isize {
    syscall3(SYS_GETDENTS64, fd as usize, buf as usize, len)
}

pub unsafe fn mount(src: *const u8, tgt: *const u8, fstype: *const u8, flags: usize, data: *const u8) -> isize {
    syscall6(SYS_MOUNT, src as usize, tgt as usize, fstype as usize, flags, data as usize, 0)
}

pub unsafe fn umount2(tgt: *const u8, flags: usize) -> isize {
    syscall2(SYS_UMOUNT2, tgt as usize, flags)
}

pub unsafe fn sethostname(name: *const u8, len: usize) -> isize {
    syscall2(SYS_SETHOSTNAME, name as usize, len)
}

/// Kernel log syscall. action: 3 = SYSLOG_ACTION_READ_ALL, 10 = SYSLOG_ACTION_SIZE_BUFFER
pub const SYSLOG_ACTION_READ_ALL: usize = 3;
pub const SYSLOG_ACTION_SIZE_BUFFER: usize = 10;

pub unsafe fn klog_read(buf: *mut u8, len: usize, action: usize) -> isize {
    syscall3(SYS_SYSLOG, action, buf as usize, len)
}

pub unsafe fn sync() {
    syscall0(SYS_SYNC);
}

#[repr(C)]
pub struct Timespec {
    pub tv_sec: i64,
    pub tv_nsec: i64,
}

/// Sleep for `ms` milliseconds (nanosleep(2)).
pub unsafe fn sleep_ms(ms: u64) {
    let ts = Timespec {
        tv_sec: (ms / 1000) as i64,
        tv_nsec: ((ms % 1000) * 1_000_000) as i64,
    };
    syscall2(SYS_NANOSLEEP, &ts as *const Timespec as usize, 0);
}

pub unsafe fn mknodat(path: *const u8, mode: usize, dev: usize) -> isize {
    syscall6(SYS_MKNODAT, AT_FDCWD as usize, path as usize, mode, dev, 0, 0)
}

pub unsafe fn fstat(fd: isize, buf: *mut u8) -> isize {
    syscall2(SYS_FSTAT, fd as usize, buf as usize)
}

/// st_rdev of an open fd (offset 40 in x86_64 struct stat), or 0 on error.
/// Used to avoid printing the same diagnostic twice on the same console device.
pub unsafe fn fd_rdev(fd: isize) -> u64 {
    let mut st = [0u8; 144];
    if fstat(fd, st.as_mut_ptr()) < 0 {
        return 0;
    }
    u64::from_le_bytes([st[40], st[41], st[42], st[43], st[44], st[45], st[46], st[47]])
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(C)]
pub struct PollFd {
    pub fd: i32,
    pub events: i16,
    pub revents: i16,
}

/// poll(2); timeout -1 = wait forever. events 1 = POLLIN.
pub unsafe fn poll(fds: *mut PollFd, nfds: usize, timeout: i32) -> isize {
    syscall3(SYS_POLL, fds as usize, nfds, timeout as isize as usize)
}

/// clock_gettime(CLOCK_REALTIME = 0); returns seconds since the Unix epoch.
pub unsafe fn realtime_secs() -> i64 {
    let mut ts = Timespec { tv_sec: 0, tv_nsec: 0 };
    syscall2(SYS_CLOCK_GETTIME, 0, &mut ts as *mut Timespec as usize);
    ts.tv_sec
}

/// clock_gettime(CLOCK_MONOTONIC = 1) in milliseconds (for key hold timing).
pub unsafe fn mono_ms() -> u64 {
    let mut ts = Timespec { tv_sec: 0, tv_nsec: 0 };
    syscall2(SYS_CLOCK_GETTIME, 1, &mut ts as *mut Timespec as usize);
    (ts.tv_sec as u64) * 1000 + (ts.tv_nsec as u64) / 1_000_000
}

/// clock_settime(CLOCK_REALTIME = 0, secs); needs CAP_SYS_TIME (PID 1 has it).
pub unsafe fn set_realtime_secs(secs: i64) -> isize {
    let ts = Timespec { tv_sec: secs, tv_nsec: 0 };
    syscall2(SYS_CLOCK_SETTIME, 0, &ts as *const Timespec as usize)
}

/// pwrite64(2): write at an absolute offset (used by the FAT formatter).
pub unsafe fn pwrite64(fd: isize, buf: *const u8, len: usize, off: u64) -> isize {
    syscall6(SYS_PWRITE64, fd as usize, buf as usize, len, off as usize, 0, 0)
}

pub unsafe fn rename(old: *const u8, new: *const u8) -> isize {
    syscall2(SYS_RENAME, old as usize, new as usize)
}

/// fork(2): returns 0 in the child and the child PID in the parent.
pub unsafe fn fork() -> isize {
    syscall0(SYS_FORK)
}

/// execve(2): replace the calling child process with a new executable.
pub unsafe fn execve(path: *const u8, argv: *const *const u8, envp: *const *const u8) -> isize {
    syscall3(SYS_EXECVE, path as usize, argv as usize, envp as usize)
}

/// wait4(2). Use options=1 (WNOHANG) for a non-blocking reap.
pub unsafe fn wait4(pid: isize, status: *mut i32, options: i32) -> isize {
    syscall4(SYS_WAIT4, pid as usize, status as usize, options as isize as usize, 0)
}

/// kill(2): signal a child whose exec/registry setup must be rolled back.
pub unsafe fn kill(pid: isize, signal: i32) -> isize {
    syscall2(SYS_KILL, pid as usize, signal as isize as usize)
}

/// close_range(2): close inherited descriptors in the forked child before exec.
pub unsafe fn close_range(first: u32, last: u32, flags: u32) -> isize {
    syscall3(SYS_CLOSE_RANGE, first as usize, last as usize, flags as usize)
}

pub unsafe fn socket(domain: i32, ty: i32, proto: i32) -> isize {
    syscall3(SYS_SOCKET, domain as usize, ty as usize, proto as usize)
}

pub unsafe fn connect(fd: isize, addr: *const u8, alen: usize) -> isize {
    syscall3(SYS_CONNECT, fd as usize, addr as usize, alen)
}

pub unsafe fn sendto(
    fd: isize,
    buf: *const u8,
    len: usize,
    flags: i32,
    addr: *const u8,
    alen: usize,
) -> isize {
    syscall6(SYS_SENDTO, fd as usize, buf as usize, len, flags as usize, addr as usize, alen)
}

pub unsafe fn recvfrom(
    fd: isize,
    buf: *mut u8,
    len: usize,
    flags: i32,
    addr: *mut u8,
    alen: *mut usize,
) -> isize {
    syscall6(SYS_RECVFROM, fd as usize, buf as usize, len, flags as usize, addr as usize, alen as usize)
}

pub unsafe fn setsockopt(
    fd: isize,
    level: i32,
    opt: i32,
    val: *const u8,
    len: usize,
) -> isize {
    syscall6(SYS_SETSOCKOPT, fd as usize, level as usize, opt as usize, val as usize, len, 0)
}

pub unsafe fn listen(fd: isize, backlog: i32) -> isize {
    syscall2(SYS_LISTEN, fd as usize, backlog as isize as usize)
}

pub unsafe fn accept4(fd: isize, addr: *mut u8, addrlen: *mut u32, flags: i32) -> isize {
    syscall4(SYS_ACCEPT4, fd as usize, addr as usize, addrlen as usize, flags as isize as usize)
}

/// getsockopt(2), including Linux SO_PEERCRED on AF_UNIX sockets.
pub unsafe fn getsockopt(fd: isize, level: i32, opt: i32, val: *mut u8, len: *mut u32) -> isize {
    syscall5(SYS_GETSOCKOPT, fd as usize, level as isize as usize, opt as isize as usize, val as usize, len as usize)
}

pub unsafe fn bind(fd: isize, addr: *const u8, alen: usize) -> isize {
    syscall3(SYS_BIND, fd as usize, addr as usize, alen)
}

pub unsafe fn ioctl(fd: isize, req: usize, arg: usize) -> isize {
    syscall3(SYS_IOCTL, fd as usize, req, arg)
}

pub unsafe fn mmap(addr: usize, len: usize, prot: usize, flags: usize, fd: isize, off: usize) -> isize {
    syscall6(SYS_MMAP, addr, len, prot, flags, fd as usize, off)
}

pub unsafe fn munmap(addr: *mut u8, len: usize) -> isize {
    syscall2(SYS_MUNMAP, addr as usize, len)
}

pub unsafe fn statfs(path: *const u8, buf: *mut u8) -> isize {
    syscall2(SYS_STATFS, path as usize, buf as usize)
}

/// newfstatat(AT_FDCWD, path, statbuf, 0): fills a 144-byte struct stat.
pub unsafe fn fstatat(path: *const u8, buf: *mut u8) -> isize {
    syscall6(SYS_NEWFSTATAT, AT_FDCWD as usize, path as usize, buf as usize, 0, 0, 0)
}

pub unsafe fn chmod(path: *const u8, mode: usize) -> isize {
    syscall2(SYS_CHMOD, path as usize, mode)
}

pub unsafe fn dup2(oldfd: isize, newfd: isize) -> isize {
    syscall2(SYS_DUP2, oldfd as usize, newfd as usize)
}

/// Linux char-device mode bits and makedev() for old-style (8 bit major) numbers.
pub const S_IFCHR: usize = 0o020000;

pub fn makedev(major: usize, minor: usize) -> usize {
    ((major & 0xff) << 8) | (minor & 0xff)
}

pub unsafe fn reboot(cmd: usize) -> isize {
    // LINUX_REBOOT_MAGIC1 / MAGIC2 / RB_* commands
    syscall6(SYS_REBOOT, 0xfee1dead, 672274793, cmd, 0, 0, 0)
}

pub unsafe fn exit_group(code: i32) -> ! {
    syscall1(SYS_EXIT_GROUP, code as usize);
    loop {
        core::hint::spin_loop();
    }
}

pub unsafe fn getpid() -> isize {
    syscall0(SYS_GETPID)
}

// Linux reboot command codes
pub const RB_AUTOBOOT: usize = 0x01234567;
pub const RB_HALT_SYSTEM: usize = 0xcdef0123;
pub const RB_POWER_OFF: usize = 0x4321fedc;
pub const RB_SW_SUSPEND: usize = 0xd000fce2;

// ---- uname ----
#[repr(C)]
pub struct Utsname {
    pub sysname: [u8; 65],
    pub nodename: [u8; 65],
    pub release: [u8; 65],
    pub version: [u8; 65],
    pub machine: [u8; 65],
    pub domainname: [u8; 65],
}

pub fn uname() -> Utsname {
    let mut u = Utsname {
        sysname: [0; 65],
        nodename: [0; 65],
        release: [0; 65],
        version: [0; 65],
        machine: [0; 65],
        domainname: [0; 65],
    };
    unsafe {
        syscall1(SYS_UNAME, &mut u as *mut Utsname as usize);
    }
    u
}

/// Return a `&str` view of a NUL-terminated utsname field.
pub fn cstr(field: &[u8; 65]) -> &str {
    let mut n = 0usize;
    while n < field.len() && field[n] != 0 {
        n += 1;
    }
    core::str::from_utf8(&field[..n]).unwrap_or("")
}

/// NUL-terminate a byte buffer holding a path.
pub fn cpath(buf: &mut [u8]) -> &[u8] {
    if buf.is_empty() {
        return buf;
    }
    let last = buf.len() - 1;
    buf[last] = 0;
    &buf[..]
}

// ---- compiler intrinsics required by no_std ----
#[no_mangle]
pub unsafe extern "C" fn memcpy(dst: *mut u8, src: *const u8, n: usize) -> *mut u8 {
    let mut i = 0;
    while i < n {
        *dst.add(i) = *src.add(i);
        i += 1;
    }
    dst
}

#[no_mangle]
pub unsafe extern "C" fn memmove(dst: *mut u8, src: *const u8, n: usize) -> *mut u8 {
    if (dst as usize) < (src as usize) {
        let mut i = 0;
        while i < n {
            *dst.add(i) = *src.add(i);
            i += 1;
        }
    } else {
        let mut i = n;
        while i > 0 {
            i -= 1;
            *dst.add(i) = *src.add(i);
        }
    }
    dst
}

#[no_mangle]
pub unsafe extern "C" fn memset(dst: *mut u8, c: i32, n: usize) -> *mut u8 {
    let mut i = 0;
    while i < n {
        *dst.add(i) = c as u8;
        i += 1;
    }
    dst
}

#[no_mangle]
pub unsafe extern "C" fn memcmp(a: *const u8, b: *const u8, n: usize) -> i32 {
    let mut i = 0;
    while i < n {
        let x = *a.add(i);
        let y = *b.add(i);
        if x != y {
            return x as i32 - y as i32;
        }
        i += 1;
    }
    0
}

#[no_mangle]
pub unsafe extern "C" fn bcmp(a: *const u8, b: *const u8, n: usize) -> i32 {
    memcmp(a, b, n)
}
