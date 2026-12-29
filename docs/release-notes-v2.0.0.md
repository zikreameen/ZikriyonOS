# ZikriyonOS 2.0.0 — Terminal Edition (production terminal release)

ZikriyonOS 2.0.0 ek terminal OS hai: Linux 7.3.11 LTS (brand `ZIKOS`) + Rust `no_std` /
no-libc userland (`zik-init` PID 1 + `zik-sh`), static ELF, koi BusyBox nahi.

## Highlights

- **Boot:** BIOS + UEFI hybrid ISO (El Torito BIOS + FAT `efi.img`), GRUB menu with
  "Safe Console / nomodeset" entry, console tee to tty0 + ttyS0, figlet ZikriyonOS banner,
  ZIKOS emblem boot logo.
- **Shell (zik-sh):** 60+ builtins — files (ls -l/-R, cat, cp -r, mv, rm -r, mkdir -p,
  touch, chmod, stat, find, edit), text (head, tail, wc, grep), disks (lsblk, mkfs FAT16 /
  ext2, mount, umount, df, sync, install), network (netinfo, ifconfig, dhcp, ping,
  nslookup, wget), system (uname, hostname, date, hwclock, uptime, free, ps, dmesg,
  zikfetch, man, log, keymap), users (whoami, id, users, login, su, passwd),
  persistence (persist, restore), control flow (for / if / ; / $? / source), pipes,
  variables, aliases, `>` redirection.
- **Input:** raw-mode line editing — history (Up/Down), Tab completion, Ctrl+C/L/U,
  spacebar dual-role keymap (hold Space + C/X/V = copy/cut/paste).
- **Persistence:** `persist` saves /etc (passwd, zikrc, resolv.conf) to disk; zik-init
  mounts the first disk at boot and restores /etc.
- **Install:** `install DISK` writes FAT16 + /boot/bzImage + /boot/initramfs.cpio.gz +
  /EFI/BOOT/BOOTX64.EFI — the disk boots on its own (UEFI).
- **Tests:** QEMU smoke tests (35 commands) + UEFI smoke test, both in CI.

## Verified

- QEMU BIOS: smoke 35/35 (`docs/qemu-boot-test-v2.0.0.txt`)
- QEMU UEFI (OVMF): smoke all passed (same file)
- CI: userland build (static ELF), script lint, defconfig, qemu-smoke (BIOS + UEFI) — green

## Not yet (next: GUI phase v2.x → v3.0.0)

- GUI: fbdev graphics, evdev input, window manager, toolkit, terminal emulator, apps
- TLS (https), TCP client polish, package manager
