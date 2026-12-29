# ZikriyonOS 6.0.0 — Desktop Edition 1.0 (pehla stable GUI desktop OS release)

ZikriyonOS 6.0.0 = pehla stable GUI desktop release. Linux 7.3.11-ZIKOS kernel ke alawa
sab kuch apna: Rust no_std/no-libc userland (zik-init PID 1 + zik-sh), apna display server
(ZikD), apna window manager (ZikWM, Noor design), apna launcher, files, terminal, settings,
editor, calc, ZikDM login screen, apna package manager (zos), apna installer (BIOS + UEFI).
Koi X11, Wayland, KDE, GTK, BusyBox nahi.

## Is release me kya hai

| Layer | Kya |
|---|---|
| Kernel | Linux 7.3.11-ZIKOS (brand, 80x80 Designer logo, ZIKOS emblem) |
| Userland | zik-init (PID 1) + zik-sh: 70+ builtins, static ELF, no_std/no_libc |
| Graphics | /dev/fb0 framebuffer (mmap), 8x8 bitmap font, PPM logo, double-buffered redraw |
| Display server | ZikD: fbdev + evdev keyboard/mouse, KD_GRAPHICS console mode |
| Window manager | ZikWM "Noor": angular windows, amber accent, left rail, clock+date pill, launcher (8 items), z-order, move/resize/maximise (F5), close (F4), minimise, right-click menu |
| Apps | terminal (zik-sh commands), files (+ `..`, file viewer), settings (toggles), system, zos, notes editor (F2 save), calc |
| Login | ZikDM login screen (`zikdm on`) — /etc/passwd hash check |
| Setup | `setup` first-boot wizard (hostname, timezone, gui autostart, zikdm) |
| Desktop boot | `gui on` + `persist` -> boot pe seedha desktop |
| Packages | `zos list/search/info/install/installed/remove` + /usr/bin/<name>.zik commands |
| Network | dhcp, ifconfig, ping, nslookup, wget http + **https (TLS 1.3)** |
| Disks | mkfs FAT16/ext2, mount, umount, df, install (superfloppy + MBR/ESP part) |
| Installer | `install DEVICE part` -> MBR + ESP + BIOS boot.img/core.img + UEFI loader — dono modes se boot |
| Tests | BIOS smoke 35, UEFI smoke, GUI smoke (desktop + F1), ziktest 31, CI 4 jobs |

## Verify (v6.0.0 ISO, QEMU)

- BIOS smoke: 35/35
- GUI smoke: desktop drawn (1280x800, 96% lit) + F1 launcher -> all passed
- UEFI smoke: all passed
- disk install (v5.9.0): BIOS + UEFI disk boot verified

## Hardware test (aapke liye baki)

docs/hardware-test-checklist.md — 13 sections (HP EliteBook + VirtualBox, BIOS + UEFI).
Report ke baad v6.0.1 me jo mile wo fix hoga.

## Known limits

- certificate chain verify nahi (TLS handshake hota hai, server Finished verify hota hai)
- koi package manager se internet repo nahi (packages ISO me)
- koi background process / fork-exec nahi
- display 1280x800 (VGA std) — doosri resolution abhi nahi
