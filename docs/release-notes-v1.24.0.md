# ZikriyonOS 1.24.0 — release candidate (terminal OS)

## Kya hai

ZikriyonOS ek Linux 7.3.11 LTS (brand `ZIKOS`) par bana terminal OS hai:
Rust `no_std` / no-libc userland (`zik-init` PID 1 + `zik-sh`), static ELF, koi BusyBox nahi.

## 1.x series me kya bana (v1.0.0 -> v1.24.0)

| Version | Feature |
|---|---|
| v1.0.0 | kernel 7.3.11-ZIKOS, logo, Rust init + shell, initramfs, QEMU boot |
| v1.1.0 | hostname/mount/free/dmesg/ps, dynamic prompt, DRM drivers, CI, BIOS+UEFI ISO |
| v1.2.x | VirtualBox DRM fix, Safe Console entry, diagnostics, console tee, UEFI boot fix, console= order |
| v1.3.0 | figlet banner, ZIKOS emblem logo, date/sleep |
| v1.4.0 | FAT16 mkfs, mount/umount, touch/cp/mv, > redirect, /etc/zikrc rc hook |
| v1.5.0 | hwclock, date -s, cp -r, head/tail/wc/grep |
| v1.6.0 | glob (* ?), rm -r, mkdir -p, chmod, df, sync |
| v1.7.0 | ls -l, stat |
| v1.8.0 | install DISK (FAT16 + /boot + UEFI loader), disk se boot |
| v1.9.0 | mkfs DEVICE ext2 (ext2 formatter), mount ext4 |
| v1.10.0 | line editing: raw mode, history, Tab completion, Ctrl+C/L/U |
| v1.11.0 | spacebar dual-role keymap (hold Space + C/X/V) |
| v1.12.0 | pipes `cmd1 | cmd2` |
| v1.13.0 | shell variables ($NAME) aur aliases |
| v1.14.0 | netinfo, ifconfig, ping (raw ICMP) |
| v1.15.0 | nslookup (DNS over UDP), zikfetch |
| v1.16.0 | ls -R, find, edit |
| v1.17.0 | dhcp client (DISCOVER/OFFER/REQUEST/ACK) |
| v1.18.0 | wget (HTTP/1.0 over TCP) |
| v1.19.0 | for/if/;/$?/source control flow |
| v1.20.0 | users: /etc/passwd, login, su, passwd |
| v1.21.0 | persistence: boot-time disk mount, persist/restore /etc |
| v1.22.0 | timezone, log, man, clean shutdown |
| v1.23.0 | QEMU smoke tests + CI qemu-smoke job |
| v1.24.0 | UEFI smoke test, hardware checklist, release notes |

## Agla: v2.0.0 (production terminal release)

v1.24.0 = release candidate. v2.0.0 tab jab:
- real hardware (HP EliteBook, BIOS + UEFI) pe checklist pass ho
- smoke tests (BIOS + UEFI) CI me green ho
- release notes + docs final ho

Uske baad GUI phase (v2.x -> v3.0.0): fbdev graphics, evdev input, window manager,
toolkit + terminal emulator, apps, launcher.
