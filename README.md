# ZikriyonOS

A minimal, bootable, from-scratch x86_64 operating system with the **ZIKOS** kernel.

- **OS name:** ZikriyonOS
- **Kernel brand:** ZIKOS (`CONFIG_LOCALVERSION="-ZIKOS"`)
- **Kernel:** Linux 7.3.11 LTS (x86_64), built from source
- **Userland:** Rust PID 1 `zik-init` + built-in shell `zik-sh` — **no BusyBox, no libc**
- **Target hardware:** refurbished x86_64 mini-PCs (HP T630, Dell Wyse 5070), laptops and desktops

```
  ZikriyonOS 32.0.0  —  Kernel: ZIKOS
  Linux 7.3.11-ZIKOS x86_64
  PID 1: zik-init (Rust, static, no BusyBox)
```

## Repository layout

```
kernel/
  zikos_defconfig              # ZIKOS kernel configuration (x86_64 defconfig + desktop/laptop support)
  patches/0001-zikos-boot-logo.patch   # swaps the Linux boot logo for the ZIKOS 80x80 CLUT224 logo
  assets/logo_zikos.ppm        # the ZIKOS logo source (plain PPM, 80x80)
userland/
  Cargo.toml                   # zik-init crate (#![no_std], no dependencies)
  .cargo/config.toml           # static freestanding link flags (-nostdlib -static)
  src/main.rs                  # PID 1: mounts /proc /sys /dev, banner, runs zik-sh
  src/shell.rs                 # zik-sh: help, clear, uname, hostname, ls, cat, echo, pwd, cd, mkdir, rm, mount, free, dmesg, ps, lsblk, uptime, reboot, poweroff, exit
  src/sys.rs                   # raw x86_64 syscall wrappers (inline asm, no libc)
initramfs/
  os-release                   # /etc/os-release (NAME="ZikriyonOS", ID=zikriyonos, ...)
  zikrc                        # /etc/zikrc rc hook, run by zik-init before zik-sh
  resolv.conf                  # /etc/resolv.conf (nameserver 10.0.2.3 for nslookup)
  passwd                       # /etc/passwd (zikriyon, root; FNV-1a 64 hash)
  timezone                     # /etc/timezone (+05:30 for date)
  build-initramfs.sh           # packs /init + /etc/os-release into initramfs.cpio.gz
scripts/
  build-kernel.sh              # fetch Linux LTS, apply ZIKOS patch, build bzImage
  build-userland.sh            # build zik-init (static) and install it as initramfs/init
  pack-iso.sh                  # optional bootable ISO (BIOS + UEFI)
  test-qemu.sh                 # headless QEMU boot test with banner/prompt checks
.github/workflows/ci.yml       # CI: userland no_std static build, bash -n/shellcheck, defconfig checks
docs/
  qemu-boot-test.txt           # v1.0.0 boot transcript
  qemu-boot-test-v1.1.0.txt    # v1.1.0 boot transcript (new built-ins + dynamic hostname)
  qemu-boot-test-v1.2.0.txt    # v1.2.0 boot transcript (lsblk + uptime added)
  qemu-boot-test-v1.2.1.txt    # v1.2.1 ISO boot via the Safe Console (nomodeset) GRUB entry
  qemu-boot-test-v1.2.2.txt    # v1.2.2 ISO boot (single-archive initramfs with /dev nodes)
  qemu-boot-test-v1.2.3.txt    # v1.2.3 ISO boot (early _start marker + early_diag line)
  qemu-boot-test-v1.2.4-uefi.txt  # v1.2.4 ISO boot in QEMU UEFI (OVMF)
  qemu-boot-test-v1.2.5.txt    # v1.2.5 ISO boot (console order + dual console tee)
  qemu-boot-test-v1.3.0.txt    # v1.3.0 ISO boot (new banner, logo, date/sleep)
  qemu-boot-test-v1.4.0.txt    # v1.4.0 ISO boot + 64 MB disk: mkfs, mount, file ops
  qemu-boot-test-v1.5.0.txt    # v1.5.0: hwclock, date -s, cp -r, head/tail/wc/grep
  qemu-boot-test-v1.6.0.txt    # v1.6.0: glob ls/rm, rm -r, mkdir -p, chmod, df, sync
  qemu-boot-test-v1.7.0.txt    # v1.7.0: ls -l, stat
  qemu-boot-test-v1.8.0.txt    # v1.8.0: install /dev/vda + boot the disk alone (UEFI)
  qemu-boot-test-v1.9.0.txt    # v1.9.0: mkfs ext2 + mount ext4 + file ops
  qemu-boot-test-v1.10.0.txt   # v1.10.0: Tab completion, history, Ctrl+C/L/U
  qemu-boot-test-v1.11.0.txt   # v1.11.0: spacebar tap-hold keymap (copy/cut/paste)
  qemu-boot-test-v1.12.0.txt   # v1.12.0: pipes (cmd1 | cmd2)
  qemu-boot-test-v1.13.0.txt   # v1.13.0: shell variables ($NAME) and aliases
  qemu-boot-test-v1.14.0.txt   # v1.14.0: netinfo, ifconfig, ping
  qemu-boot-test-v1.15.0.txt   # v1.15.0: nslookup (DNS over UDP), zikfetch
  qemu-boot-test-v1.16.0.txt   # v1.16.0: ls -R, find, edit
  qemu-boot-test-v1.17.0.txt   # v1.17.0: dhcp (DISCOVER/OFFER/REQUEST/ACK)
  qemu-boot-test-v1.18.0.txt   # v1.18.0: wget (HTTP over TCP)
  qemu-boot-test-v1.19.0.txt   # v1.19.0: for/if/;/status/source control flow
  qemu-boot-test-v1.20.0.txt   # v1.20.0: users, login, su, passwd
  qemu-boot-test-v1.21.0.txt   # v1.21.0: persistence (persist, boot-time /etc restore)
  qemu-boot-test-v1.22.0.txt   # v1.22.0: timezone, log, man, clean shutdown
  qemu-boot-test-v1.23.0.txt   # v1.23.0: smoke test run (35/35)
  qemu-boot-test-v1.24.0.txt   # v1.24.0: smoke 35/35 + UEFI smoke
  qemu-boot-test-v2.0.0.txt    # v2.0.0: smoke 35/35 + UEFI smoke
  qemu-boot-test-v2.1.0.txt    # v2.1.0: smoke 35/35 + UEFI smoke
  release-notes-v2.1.0.md      # v2.1.0: HTTPS, cursor editing, ziktest
  qemu-boot-test-v3.0.0.txt    # v3.0.0: smoke 35/35 + UEFI smoke
  qemu-boot-test-v3.0.0-zos.txt # v3.0.0: zos package manager test
  release-notes-v3.0.0.md      # v3.0.0: logo, zos
  qemu-boot-test-v4.0.0.txt    # v4.0.0: smoke 35/35 + UEFI smoke
  release-notes-v4.0.0.md      # v4.0.0: framebuffer graphics
  fb-gui-v4.0.0-screenshot.png # fb gui screendump (1280x800)
  qemu-boot-test-v4.1.0.txt    # v4.1.0: ZikD gui + evdev keys test
  release-notes-v4.1.0.md      # v4.1.0: ZikD, ZikWM, Noor design
  zikd-noor-v4.1.0-focus1.png  # ZikD desktop, focus on zik-sh
  zikd-noor-v4.1.0-focus2.png  # ZikD desktop, focus on zos
  qemu-boot-test-v4.2.0.txt    # v4.2.0: terminal window + mouse drag test
  release-notes-v4.2.0.md      # v4.2.0: terminal window, mouse
  zikd-terminal-v4.2.0.png     # terminal window me uname ka output
  zikd-drag-v4.2.0.png         # mouse se window drag
  qemu-boot-test-v4.3.0.txt    # v4.3.0: launcher + files window test
  release-notes-v4.3.0.md      # v4.3.0: launcher, files window, autostart
  zikd-launcher-v4.3.0.png     # ZikD launcher overlay
  zikd-files-v4.3.0.png        # files window (/etc)
  qemu-boot-test-v4.4.0.txt    # v4.4.0: window buttons + files nav test
  release-notes-v4.4.0.md      # v4.4.0: close/minimise, files nav
  zikd-files-nav-v4.4.0.png    # files window selection highlight
  zikd-close-v4.4.0.png        # F4 ke baad window band, focus terminal
  qemu-boot-test-v4.5.0.txt    # v4.5.0: .. navigation + viewer test
  release-notes-v4.5.0.md      # v4.5.0: .., viewer, right-click menu
  zikd-dotdot-v4.5.0.png       # files window with '..' entry
  zikd-viewer-v4.5.0.png       # file viewer overlay (zikrc)
  qemu-boot-test-v4.6.0.txt    # v4.6.0: desktop autostart via persist (2 boots)
  release-notes-v4.6.0.md      # v4.6.0: autostart persist, date pill
  zikd-boot-autostart-v4.6.0.png # boot pe desktop (date pill ke saath)
  qemu-boot-test-v5.0.0.txt    # v5.0.0: launcher 6 items + settings window
  release-notes-v5.0.0.md      # v5.0.0: Desktop Edition
  zikd-launcher-v5.0.0.png     # launcher (6 items)
  zikd-settings-v5.0.0.png     # settings window
  qemu-boot-test-v5.1.0.txt    # v5.1.0: maximise + z-order test
  release-notes-v5.1.0.md      # v5.1.0: window management
  zikd-maximise-v5.1.0.png     # F5 maximised terminal
  zikd-zorder-v5.1.0.png       # z-order: zos raised to top
  qemu-boot-test-v5.2.0.txt    # v5.2.0: settings toggles + wallpaper test
  release-notes-v5.2.0.md      # v5.2.0: settings toggles, wallpaper
  zikd-settings-toggles-v5.2.0.png # settings window with 3 toggle rows
  zikd-wallpaper-qamar-v5.2.0.png  # Qamar wallpaper
  qemu-boot-test-v5.3.0.txt    # v5.3.0: editor + calc test
  release-notes-v5.3.0.md      # v5.3.0: notes editor, calc
  zikd-editor-v5.3.0.png       # notes window (hello world)
  zikd-calc-v5.3.0.png         # calc window (12+30 = 42)
  qemu-boot-test-v5.4.0.txt    # v5.4.0: ZikDM login screen test
  release-notes-v5.4.0.md      # v5.4.0: ZikDM
  zikdm-login-v5.4.0.png       # ZikDM login screen
  zikdm-desktop-v5.4.0.png     # login ke baad desktop
  qemu-boot-test-v5.5.0.txt    # v5.5.0: setup wizard test
  release-notes-v5.5.0.md      # v5.5.0: setup wizard
  qemu-boot-test-v5.6.0.txt    # v5.6.0: gui_smoke + BIOS smoke
  release-notes-v5.6.0.md      # v5.6.0: GUI smoke test in CI
  qemu-boot-test-v5.7.0.txt    # v5.7.0: install part + UEFI disk boot
  release-notes-v5.7.0.md      # v5.7.0: MBR + ESP installer
  qemu-boot-test-v5.8.0.txt    # v5.8.0: BIOS smoke + GUI smoke
  release-notes-v5.8.0.md      # v5.8.0: Desktop Edition RC
  qemu-boot-test-v5.9.0.txt    # v5.9.0: BIOS + UEFI disk boot
  release-notes-v5.9.0.md      # v5.9.0: BIOS disk boot
  qemu-boot-test-v6.0.0.txt    # v6.0.0: BIOS + GUI + UEFI smoke
  release-notes-v6.0.0.md      # v6.0.0: Desktop Edition 1.0
  qemu-boot-test-v6.0.1.txt    # v6.0.1: VirtualBox safe-graphics entry test
  release-notes-v6.0.1.md      # v6.0.1: VirtualBox stability
  release-notes-v2.0.0.md      # v2.0.0 Terminal Edition release notes
  hardware-test-checklist.md   # HP EliteBook / VirtualBox (BIOS + UEFI) checklist
  release-notes-v1.24.0.md     # 1.x series summary + v2.0.0 plan
  virtualbox-guide.md          # VirtualBox runbook (BIOS + UEFI, VMSVGA/VBoxSVGA)
README.md
.gitignore
```

## What "ZIKOS" branding does (and does not) change

Only safe, user-visible branding — **no global search/replace of `linux` in kernel source or headers**:

1. `CONFIG_LOCALVERSION="-ZIKOS"` → `uname -r` reports `7.3.11-ZIKOS`.
2. `drivers/video/logo/logo_linux_clut224.ppm` is replaced by the ZIKOS 80x80 logo (via the patch).
3. `/etc/os-release` in the initramfs: `NAME="ZikriyonOS"`, `ID=zikriyonos`,
   `PRETTY_NAME="ZikriyonOS (ZIKOS Kernel)"`.
4. The boot/init banner printed by `zik-init`.

## Build

Requirements on the build machine: `gcc`, `make`, `flex`, `bison`, `bc`, `libelf-dev`,
`libssl-dev`, `cpio`, `gzip`, `curl`, `rustc`/`cargo`, and `qemu-system-x86_64` for the test.

```bash
# 1. Build the Rust userland (static, no libc) -> initramfs/init
scripts/build-userland.sh

# 2. Pack the initramfs
initramfs/build-initramfs.sh

# 3. Fetch + configure + build the ZIKOS kernel -> build/linux/arch/x86/boot/bzImage
scripts/build-kernel.sh

# 4. Boot it headless in QEMU
scripts/test-qemu.sh
```

`build-kernel.sh` downloads the Linux 7.3.y LTS tarball (~270 MB), applies
`kernel/patches/0001-zikos-boot-logo.patch`, copies `kernel/zikos_defconfig` to `.config`,
runs `make olddefconfig` and builds `bzImage`.

## Kernel configuration highlights (`kernel/zikos_defconfig`)

| Area | Options |
|---|---|
| Brand | `LOCALVERSION="-ZIKOS"`, `LOGO=y`, `LOGO_LINUX_CLUT224=y` |
| Storage / FS | `BLK_DEV_NVME`, `SATA_AHCI`, `USB_STORAGE`, `EXT4_FS`, `BTRFS_FS`, `VFAT_FS`, `DEVTMPFS`, `DEVTMPFS_MOUNT`, `PROC_FS`, `SYSFS` |
| Boot / UEFI | `EFI`, `EFI_STUB`, `FB_EFI`, `FRAMEBUFFER_CONSOLE` |
| Graphics | `DRM`, `DRM_I915`, `DRM_AMDGPU`, `DRM_SIMPLEDRM`, `DRM_BOCHS` (QEMU stdvga), `DRM_VBOXVIDEO` (VirtualBox VBoxSVGA), `DRM_VMWGFX` (VirtualBox VMSVGA), `DRM_VIRTIO_GPU`, `FB_VESA` |
| Input / USB | `USB_XHCI_HCD`, `USB_EHCI_HCD`, `HID_GENERIC`, `INPUT_EVDEV`, `SERIO_I8042` |
| Power / ACPI | `ACPI`, `ACPI_BATTERY`, `ACPI_AC`, `CPU_FREQ` |
| Networking | `NET`, `INET`, `ETHERNET`, `CFG80211`, `MAC80211`, `WLAN`, `E1000E`, `R8169`, `IWLWIFI`, `ATH9K`, `RTW88` |
| Audio | `SOUND`, `SND`, `SND_HDA_INTEL` |

All drivers are built in (`=y`), so a single `bzImage` boots without any module tree.

## zik-sh built-in commands

`help`, `clear`, `uname`, `hostname [NAME]`, `ls`, `cat`, `echo`, `pwd`, `cd`, `mkdir`,
`rm` (`-r`), `touch`, `cp` (`-r`), `mv`, `mkfs` (`[ext2]`), `install`, `mount`, `umount`, `chmod`, `stat`, `df`, `sync`, `free`, `dmesg`, `ps`, `lsblk`, `uptime`, `date` (`-s`), `hwclock`, `sleep`, `head`, `tail`, `wc`, `grep`, `keymap`, `set`, `unset`, `alias`, `unalias`, `netinfo`, `ifconfig`, `dhcp`, `ping`, `nslookup`, `wget` (http+https), `zikfetch`, `ziktest`, `zos`, `fb`, `gui`, `zikdm`, `setup`, `find`, `edit`, `true`, `false`, `source`, `whoami`, `id`, `users`, `login`, `su`, `passwd`, `persist`, `restore`, `log`, `man`, plus `for`/`if`/`;`/`$?` control flow, `reboot`, `poweroff`, `exit`.

**Dynamic hostname prompt (v1.1.0):** the hostname defaults to `ZIKOS` at boot, so the
prompt starts as `zikriyon@ZIKOS:~$`. `hostname <name>` calls `sethostname(2)` and the
prompt immediately becomes `zikriyon@<name>:~$`:

```
zikriyon@ZIKOS:~$ hostname edge-pc1
hostname set to edge-pc1
zikriyon@edge-pc1:~$ uname
Linux edge-pc1 7.3.11-ZIKOS #2 ... x86_64
```

Other new built-ins read `/proc` and the kernel ring buffer directly:
`mount` → `/proc/mounts`, `free` → `/proc/meminfo`, `dmesg` → `syslog(2)` READ_ALL,
`ps` → numeric PID dirs in `/proc` + `/proc/<pid>/comm`,
`lsblk` → `/sys/block/*/size` (+ `/proc/partitions` fallback),
`uptime` → `/proc/uptime`.

## VirtualBox

Runbook: [`docs/virtualbox-guide.md`](docs/virtualbox-guide.md) — VM settings
(4 vCPU, 2048–4096 MB RAM, VMSVGA/VBoxSVGA, Enable EFI toggle), BIOS vs UEFI test,
serial log capture and troubleshooting.

**v32.0.0 — Aero Light theme toggle:** `/etc/zikrc` `theme dark` -> noor-dark; `fontscale 2` -> 2x text.

**v31.0.0 — Aero Light polish:** glass title bar (specular + bevel) + taskbar active window pills.

**v30.0.0 — Aero Light theme:** Windows 11 Light palette (#DCE8F8 sky, #FFFFFF windows, #0067C0 cobalt), left rail removed, light glass taskbar with active underline.

**v29.0.0 — Windows 11 feel batch 20 (final):** wallpaper gradient cache (WALLBUF memcpy blit).

**v28.0.0 — Windows 11 feel batch 19:** ZikDM lock screen clock + date.

**v27.0.0 — Windows 11 feel batch 18:** logo PPM cache (per-redraw disk read hataya).

**v26.0.0 — Windows 11 feel batch 17:** Files sidebar (Home/Root//etc//tmp, clickable).

**v25.0.0 — Windows 11 feel batch 16:** F12 overlay me F8 installer line add.

**v24.0.0 — Windows 11 feel batch 15:** Files window shortcuts — h = /root, r = /.

**v23.0.0 — Windows 11 feel batch 14:** installer wizard GUI (F8 -> Enter installs to /dev/vda).

**v22.0.0 — Windows 11 feel batch 13:** Zinkyte HTML view (tags stripped, entities decoded).

**v21.0.0 — Windows 11 feel batch 12:** F12 shortcut overlay updated with all new shortcuts.

**v20.0.0 — Windows 11 feel batch 11:** settings section header (PERSONALIZATION) + selection shift fix.

**v19.0.0 — Windows 11 feel batch 10:** double-click title bar = maximise/restore.

**v18.0.0 — Windows 11 feel batch 9:** quick settings timezone row (5 rows: wallpaper, timezone, about, settings, power).

**v17.0.0 — Windows 11 feel batch 8:** dock hover tooltip (window title preview).

**v16.0.0 — Windows 11 feel batch 7:** drag-to-edge snap (top = maximise, left/right = half).

**v15.0.0 — Windows 11 feel batch 6:** calendar flyout (dock clock click -> month grid, today highlighted).

**v14.0.0 — Windows 11 feel batch 5:** rounded window corners (desktop gradient colour se cut).

**v13.0.0 — Windows 11 feel batch 4:** centered taskbar (start + pinned apps center, tray right).

**v12.0.0 — Windows 11 feel batch 3:** launcher tile grid (search + 2x4 tiles).

**v11.0.0 — Windows 11 feel batch 2:** snap layouts (Alt+Left/Right/Up) + desktop icons (Files, Zinkyte, Settings).

**v10.0.0 — Windows 11 feel batch 1:** 60 fps tick (16 ms), cursor subpixel accumulator, Alt+Tab task switcher.

**v9.2.0 — performance:** deferred redraw (one draw per poll cycle, not per mouse event) + 1 s sys_stats cache.

**v9.1.0 — UI polish:** classic arrow cursor (outline + shadow), gradient window title bars + focus highlight.

**v9.0.0 — direct GUI boot + Zinkyte GUI:** GRUB default = Desktop (no choosing, timeout 2 s);
console `q` exits the desktop; Zinkyte browser panel (F7: search/address input + results).

**v8.1.0 — Cosmic Edition phase 11:** system tray in the dock (NET / VOL / BAT) + clock.

**v8.0.0 — Zinkyte browser:** `zinkyte <query|url>` builtin, engines zinkyte (default) /
google / bing / duckduckgo / brevo, `zinkyte engine <name>` (saved in /etc/zinkte.conf).

**v7.9.0 — Cosmic Edition phase 10:** bottom dock (emblem, pinned apps, clock).

**v7.8.0 — Cosmic Edition phase 9:** Zikriyon Store (F6: zos packages, Enter installs).

**v7.7.0 — Cosmic Edition phase 8:** workspace overview (F3: window list, Enter focuses).

**v7.6.0 — Cosmic Edition phase 7:** notification center (bell button: boot, RAM used, uptime).

**v7.5.0 — Cosmic Edition phase 6:** System Monitor window (live RAM/LOAD/UPTIME bars).

**v7.4.0 — Cosmic Edition phase 5:** quick settings panel (QS button: wallpaper, about, settings, power).

**v7.3.0 — Cosmic Edition phase 4:** About ZikriyonOS panel (system widget click).

**v7.2.0 — Cosmic Edition phase 3:** launcher app search (type to filter, Backspace/Esc, Enter opens).

**v7.1.0 — Cosmic Edition phase 2:** power menu (clock pill click -> Shut down / Restart / Cancel).

**v7.0.0 — Cosmic Edition theme (phase 1):** violet/electric-blue cosmic palette, desktop
widgets (clock+date card, RAM/LOAD/UPTIME card), recolored wallpapers + windows.

**v6.0.5 — touchscreen support:** ZikD absolute pointer (`EV_ABS` + `BTN_TOUCH`), touch
laptops pe tap/drag; poll keyboard + mouse + touch.

**v6.0.4 — boot splash + clean desktop + F12 shortcuts:** boot pe logo splash (progress bar),
desktop pe sirf terminal window khula (baaki launcher se), F12 shortcut overlay,
mouse 3/4 speed, focus loop fix.

**v6.0.3 — direct desktop boot + mouse speed:** GRUB entry "Desktop — direct ZikD"
(`zikgui` cmdline flag -> seedha ZikD desktop, shell prompt ke bina); mouse half-speed
(VirtualBox PS/2 deltas /2 + clamp).

**v6.0.2 — VirtualBox framebuffer fix:** VirtualBox entry ka gfxpayload mode list
(1280x800 -> 1024x768 -> 800x600) + naya "VirtualBox / safe graphics 1024x768" entry.

**v6.0.1 — VirtualBox stability:** GRUB entry "VirtualBox / safe graphics 1280x800"
(gfxpayload 1280x800 + nomodeset -> vesafb/efifb = /dev/fb0) so ZikD desktop works in
VirtualBox (VMSVGA); better /dev/fb0 error message.

**v6.0.0 — Desktop Edition 1.0 (pehla stable GUI desktop OS release):** ZikD + ZikWM
(Noor) + launcher + files + terminal + settings + notes + calc + ZikDM + setup + zos +
BIOS/UEFI installer; BIOS/UEFI/GUI smoke green.

**v5.9.0 — BIOS disk boot:** `install DEVICE part` ab MBR boot code (boot.img) + GRUB
i386-pc core.img (LBA 1) bhi likhta hai -> installed disk BIOS aur UEFI dono se boot hota hai.

**v5.8.0 — Desktop Edition release candidate:** hardware checklist (13 sections: GUI,
ZikDM, setup, install part), release notes; BIOS smoke 35/35 + GUI smoke green.
v6.0.0 ke liye baki: real hardware test + BIOS disk boot.

**v5.7.0 — partition-table installer:** `install DEVICE part` — MBR partition table +
ESP (type 0xEF, LBA 2048) + FAT16 us partition pe; GRUB me part_msdos/part_gpt modules
(partitioned disk se UEFI boot verified).

**v5.6.0 — stability: GUI smoke test in CI:** `tests/gui_smoke.py` — ZikD desktop draw check
+ F1 launcher check (QEMU screendump, PPM parser khud), CI qemu-smoke job me teesra step.

**v5.5.0 — setup (first-boot wizard):** `setup` — hostname, timezone, gui autostart,
ZikDM login; `/etc` files likhta hai (hostname turant lagta hai).

**v5.4.0 — ZikDM login screen:** `zikdm on` -> `gui`/boot pe user + password screen
(Noor card, logo, password dots, /etc/passwd hash check), sahi password pe desktop;
`zikdm off` band; /etc/zikdm persist me bhi.

**v5.3.0 — naye GUI apps:** notes (editor — type, F2 save to /root/notes.txt) aur calc
(0-9 + - * /, Enter = evaluate, precedence ke saath); launcher 8 items, 7 windows.

**v5.2.0 — settings toggles + wallpaper:** settings window me Enter se toggle — gui autostart
on/off, timezone cycle, wallpaper (Noor/Qamar/Sahar palette).

**v5.1.0 — window management:** maximise (F5 / □ button), z-order (focused window on top),
resize (bottom-right corner drag), double-buffered redraw (no flicker).

**v5.0.0 — Desktop Edition:** settings window (hostname, timezone, gui autostart, version,
display), launcher 6 items, rail 5 items — ZikD + ZikWM (Noor) + launcher + files + terminal
+ settings, sab apna.

**v4.6.0 — boot pe desktop + date pill:** `persist` ab `/etc/autogui` aur `/etc/timezone` bhi
saves karta hai; boot pe zik-init autogui restore karke `gui` chalata hai → seedha Noor
desktop. Top pill me clock + date (`22:48  29 Dec`).

**v4.5.0 — files `..` + file viewer + right-click menu:** files window me `..` (up), file par
Enter se viewer overlay (content), desktop pe right-click menu (Terminal, Files, Close menu).

**v4.4.0 — window buttons + files navigation:** title bar me x (close) aur — (minimise)
buttons (mouse click), F4 = focused window close, files window me Up/Down selection + Enter
se directory me jao, Tab closed windows skip karta hai, launcher se band window dobara khulti hai.

**v4.3.0 — launcher + files window + GUI autostart:** F1 / Z emblem se app menu (Terminal,
zos, Files, System, Quit), files window (/etc listing), `gui on` = boot pe desktop
(/etc/autogui), `gui off` = band.

**v4.2.0 — ZikD terminal window + mouse:** live terminal window (type a command, Enter,
output window me), evdev mouse (cursor, click focus, title-bar drag), KD_GRAPHICS se fbcon
overdraw band.

**v4.1.0 — ZikD display server + ZikWM (Noor design):** `gui` builtin — apna display server
(fbdev + evdev), angular windows (cut corner), left rail with Z emblem, floating clock pill,
Tab focus / arrows move / Esc quit. Koi X11, Wayland, KDE nahi.

**v4.0.0 — framebuffer graphics:** `fb` builtin — /dev/fb0 par drawing (mmap): `fb info`,
`fb clear`, `fb rect`, `fb text`/`btext` (8x8 font), `fb logo X Y [SCALE]`, `fb gui` (desktop
demo). Screenshot: `docs/fb-gui-v4.0.0-screenshot.png`.

**v3.0.0 — naya logo + zos package manager:** naya Designer logo kernel boot logo me
(kernel 7.3.11-ZIKOS #6), `zos` package manager (`list`, `search`, `info`, `install`,
`installed`, `remove`), installed `/usr/bin/<name>.zik` scripts command ki tarah chalte hain,
bundled packages: hello, sysinfo, motd, zikcalc.

**v2.1.0 — HTTPS + cursor editing + ziktest:** `wget https://` (TLS 1.3: X25519 +
ChaCha20-Poly1305 + SHA-256/HKDF), Left/Right arrows se cursor editing (insert/backspace/
delete/Home/End), `ziktest` (31-check self test), `mkfs /dev/sda/` trailing slash fix,
network hints, pipe+redirect fix.

**v2.0.0 — Terminal Edition (production terminal release):** version bump + final release
notes (`docs/release-notes-v2.0.0.md`); BIOS + UEFI smoke tests green; no functional change
over v1.24.0.

**v1.24.0 — release candidate:** UEFI smoke test (`tests/smoke_uefi.py`, OVMF, CI me bhi),
hardware test checklist (`docs/hardware-test-checklist.md` — HP EliteBook, VirtualBox BIOS
+ UEFI) aur release notes (`docs/release-notes-v1.24.0.md`).

**v1.23.0 — automated smoke tests:** `tests/smoke.py` boots the ISO in QEMU (serial) and
checks 35 commands (files, pipes, control flow, users, man, log, stat, chmod ...); the CI
job `qemu-smoke` downloads the latest release ISO and runs it. Local: `tests/run.sh`.

**v1.22.0 — polish:** `date` local time from `/etc/timezone` (`date -u` = UTC), `log
MESSAGE` appends to `/var/log/zikos.log` (`log` shows it), `man COMMAND` one-line help for
54 builtins, and `poweroff`/`reboot` now unmount /mnt, log the shutdown and sync.

**v1.21.0 — persistence:** at boot zik-init finds the first disk that mounts (ext4, then
vfat) on /mnt, restores `/etc/passwd` and runs `/mnt/etc/zikrc`; `persist` copies
`/etc/passwd`, `/etc/zikrc`, `/etc/resolv.conf` to `/mnt/etc`, `restore` copies them back.

**v1.20.0 — users and login:** `/etc/passwd` (name:hash:uid:gid:home, FNV-1a 64 password
hash), builtins `whoami`, `id`, `users`, `login [USER]`, `su USER`, `passwd` (no-echo
password prompt, rewrites /etc/passwd). Default users: zikriyon (password zikos) and root
(password root).

**v1.19.0 — shell control flow:** `for V in a b c; do CMD; done`, `if CMD; then CMD; else
CMD; fi`, `;` to run several commands, `$?` exit status (grep/ping/wget/cat/touch/mkdir/rm/
cp set it), `true` / `false`, and `source FILE` to run a script file.

**v1.18.0 — TCP + wget:** `wget http://HOST[:PORT]/PATH [OUTFILE]` — HTTP/1.0 GET over a
TCP socket (`socket`/`connect`/`read`), host resolved via DNS (`/etc/resolv.conf`),
response headers parsed (status check), body written to FILE or printed.

**v1.17.0 — DHCP client:** `dhcp [DEV]` — DISCOVER → OFFER → REQUEST → ACK over a UDP
broadcast socket (SO_BROADCAST + SO_BINDTODEVICE), then sets IPv4/mask via ioctl; prints
the router, DNS and lease time. No manual `ifconfig` needed any more.

**v1.16.0 — ls -R, find, edit:** recursive listing (`ls -R [dir]`), recursive name search
(`find PATTERN [DIR]`, glob `*` and `?`) and a tiny line editor (`edit FILE`: type lines,
`.` saves and quits, `:w` writes, `:p` prints, `:q` quits without saving).

**v1.15.0 — DNS + zikfetch:** `nslookup NAME [SERVER]` — DNS A lookup over a UDP socket
(server from `/etc/resolv.conf`, default 10.0.2.3); `zikfetch` — ZikriyonOS system info
with the ZIKOS wordmark (kernel, uptime, memory, host).

**v1.14.0 — networking:** `netinfo` (interfaces from /sys/class/net), `ifconfig DEV IP
[MASK]` (SIOCSIFADDR / SIOCSIFNETMASK / SIOCSIFFLAGS via ioctl), `ping IP [COUNT]`
(AF_INET raw ICMP socket — kernel does ARP and routing).

**v1.13.0 — shell variables and aliases:** `set NAME VALUE` (use `$NAME` in commands),
`set` lists them, `unset NAME`; `alias NAME=CMD` (`alias` lists, `unalias NAME`).
Defaults in `/etc/zikrc`: `set OS ZikriyonOS`, `set VERSION 1.13.0`, `alias ll=ls -l`.

**v1.12.0 — pipes:** `cmd1 | cmd2` (up to 4 stages) — the output of one command is fed to
the next one as a file (grep / head / tail / wc / cat). E.g. `dmesg | grep usb`,
`ls /etc | wc`, `cat /etc/os-release | head -n 3`.

**v1.11.0 — spacebar dual-role keymap:** tap Space = normal space; hold Space >= 180 ms
then C = copy, X = cut, V = paste (line clipboard). Tune with `keymap spacehold MS`,
`keymap copy KEY`, `keymap cut KEY`, `keymap paste KEY`, `keymap show` — the defaults are
written in `/etc/zikrc`. Ctrl+C stays Ctrl+C (cancel line).

**v1.10.0 — line editing:** raw-mode console (termios via ioctl), command history with
Up/Down arrows (16 entries), Tab completion (builtin names + file paths), Ctrl+C (cancel
line), Ctrl+L (clear screen), Ctrl+U (erase line).

**v1.9.0 — ext2 formatter:** `mkfs DEVICE ext2` writes an ext2 filesystem (1 KiB blocks,
8192 blocks/group, 1024 inodes/group, backup superblocks, FILETYPE) that the kernel's ext4
driver mounts: `mount /dev/vda /mnt ext4`. `mkfs DEVICE` still writes FAT16 by default.

**v1.8.0 — install to disk:** `install DEVICE` — from the ISO, formats the disk FAT16 and
copies `/boot/bzImage`, `/boot/initramfs.cpio.gz` and `/EFI/BOOT/BOOTX64.EFI` from the ISO
(`/dev/sr0`, iso9660 read-only mount), so the disk boots on its own with UEFI.

**v1.7.0 — file metadata:** `ls -l` (long listing: mode, size, name) and `stat FILE`
(mode, size, links, inode, uid/gid, mtime) via `newfstatat(2)`.

**v1.6.0 — shell polish:** globbing in `ls`/`rm` (`*`, `?`), `rm -r` (recursive delete),
`mkdir -p`, `chmod MODE FILE`, `df` (statfs per mount point) and `sync`.

**v1.5.0 — time + text tools:** `hwclock` (reads /proc/driver/rtc; `hwclock -s` sets the
system clock from the RTC), `date -s EPOCH` (clock_settime), `cp -r` (recursive directory
copy), and `head`/`tail`/`wc`/`grep` text utilities.

**v1.4.0 — disks, FAT16 and file tools:** new zik-sh builtins `touch`, `cp`, `mv`,
`mkfs DEVICE` (writes a FAT16 filesystem), `mount DEV DIR [fs]`, `umount DIR`, plus simple
`cmd > FILE` redirection. `/etc/zikrc` rc hook: zik-init runs its lines before the shell
starts. Verified in QEMU with a 64 MB virtio disk: lsblk → mkfs /dev/vda → mount /dev/vda
/mnt → touch/echo >/cat/cp/mv/rm → umount.

**v1.3.0 — logo + banner + new builtins:** the boot banner is the figlet
"ZikriyonOS" wordmark (it used to read "ZiiyooOS" — a broken ASCII art), the kernel boot
logo is a new ZIKOS emblem (cyan "Z" in a frame + ZIKOS caption, 80x80), and zik-sh has
two new builtins: `date` (UTC date/time from `clock_gettime`) and `sleep N`.

**v1.2.5 — console= order + dual console:** GRUB now passes
`console=ttyS0,115200 console=tty0` so tty0 (screen + keyboard) is `/dev/console`;
zik-init tees output to `/dev/tty0` and `/dev/ttyS0` (via
`/sys/class/tty/console/active`) and polls both for input. Fixes the v1.2.4 blank screen
after `Run /init as init process` (output was going to ttyS0 / the serial log only).

**v1.2.4 — UEFI boot fixed:** the El Torito EFI entry now points at `efi.img` (a FAT
image with `/EFI/BOOT/BOOTX64.EFI`) instead of the raw binary, `grub.cfg` starts with
`search --no-floppy --set=root --file /boot/bzImage`, and loads `all_video` +
`gfxpayload=text` (otherwise UEFI GRUB fails with `no suitable video mode found`).
Boots in QEMU UEFI (OVMF) and BIOS; VirtualBox "Enable EFI" now works.

**v1.2.3 — early PID 1 markers + hold loop:** `_start` writes
`zik-init: _start reached (PID 1)` with a raw `write(2)` before any Rust code, then
`early_diag()` writes `zik-init: PID 1 entered, …` to stdout, stderr, `/dev/console` and
`/dev/ttyS0`. A console failure or panic now sleeps forever (hold loop) instead of
calling `reboot(RB_HALT_SYSTEM)` — no more `reboot: System halted`. `CONFIG_DEBUG_WX`
and `CONFIG_SECURITY_SELINUX` are off (the `CPA detected W^X violation` warning and
`SELinux: Initializing.` are gone); `CONFIG_STRICT_KERNEL_RWX` stays on.

**v1.2.2 — PID 1 diagnostics:** `zik-init` now mounts /dev, /proc, /sys and reports any
failure with its error code, creates `/dev/console` and `/dev/null` itself if devtmpfs
did not, attaches fd 0/1/2 to `/dev/console`, and on a failed console read prints the
errno to stdout, `/dev/console` and `/dev/ttyS0`, re-attaches the console, and only then
halts — never silently. The initramfs is one cpio newc archive holding `/init`,
`/bin/zik-sh`, `/etc/os-release`, `/dev/console` and `/dev/null`.

**v1.2.1 — important for VirtualBox:** the DRM guest drivers fail to bind there
(`drm:vmwgfx unsupported hypervisor` with VMSVGA, `drm:vbox_hw_init *ERROR*
vboxvideo: vbva_enable failed; hgsm_get_mode_hints failed: -5` with VBoxSVGA) and the
machine stopped at `reboot: System halted`. The ISO's GRUB menu now has a
**“ZikriyonOS 1.2.1 (Safe Console / nomodeset)”** entry (and a verbose twin) that adds
`nomodeset` so no DRM driver binds and the VGA/EFI text console is used — pick it in
VirtualBox and you get the banner and `zikriyon@ZIKOS:~$`. `zik-init` also retries a
failed console read for ~10 s before halting instead of stopping at the first error.

## Boot in QEMU

```bash
qemu-system-x86_64 -kernel build/linux/arch/x86/boot/bzImage \
  -initrd initramfs/initramfs.cpio.gz -append "console=ttyS0" -nographic -m 512M
```

You should see the ZikriyonOS banner and the `zikriyon@ZIKOS:~$` prompt, with no kernel panic.

## Testing on real hardware (Ventoy USB)

1. Copy the two artifacts onto your Ventoy USB stick (exFAT/NTFS partition):
   - `bzImage` — the ZIKOS kernel
   - `initramfs.cpio.gz` — the Rust initramfs
2. In Ventoy, press **F2 (Boot in wimboot / grub mode)** or use a GRUB entry:

   ```
   linux /bzImage console=tty0 console=ttyS0,115200
   initrd /initramfs.cpio.gz
   ```

   Or boot from the GRUB shell: `linux (hd0,gpt1)/bzImage` then `initrd (hd0,gpt1)/initramfs.cpio.gz`
   then `boot`.
3. For UEFI machines the kernel has `EFI_STUB=y`, so it can also be booted directly
   (`\bzImage` via EFI shell or `efibootmgr`).
4. Serial console (115200 8N1) shows the same banner/prompt when `console=ttyS0` is in the command line.

## Verified build (v1.2.3)

| Item | Value |
|---|---|
| Kernel | Linux 7.3.11 LTS (`7.3.y`), `uname -r` → `7.3.11-ZIKOS` (build #4, `DEBUG_WX=n`, `SELINUX=n`) |
| `bzImage` | 21,197,824 bytes (20.2 MB) |
| `initramfs.cpio.gz` | 65,432 bytes — one cpio archive: /init, /bin/zik-sh, /etc/os-release, /dev/console, /dev/null |
| `ZikriyonOS-v1.2.3.iso` | 26,978,304 bytes (25.7 MB) — BIOS + UEFI, Safe Console GRUB entries |
| `zik-init` (static ELF) | 62,016 bytes, statically linked, stripped |
| QEMU test | ISO boots via default entry and Safe Console / nomodeset → `zikriyon@ZIKOS:~$`; early markers printed once, no SELinux / W^X lines, no panic |

Full QEMU boot transcript: [`docs/qemu-boot-test-v1.2.3.txt`](docs/qemu-boot-test-v1.2.3.txt)
(v1.2.2: [`docs/qemu-boot-test-v1.2.2.txt`](docs/qemu-boot-test-v1.2.2.txt),
 v1.2.1: [`docs/qemu-boot-test-v1.2.1.txt`](docs/qemu-boot-test-v1.2.1.txt),
 v1.2.0: [`docs/qemu-boot-test-v1.2.0.txt`](docs/qemu-boot-test-v1.2.0.txt),
 v1.1.0: [`docs/qemu-boot-test-v1.1.0.txt`](docs/qemu-boot-test-v1.1.0.txt),
 v1.0.0: [`docs/qemu-boot-test.txt`](docs/qemu-boot-test.txt))

```
zik-init: _start reached (PID 1)                    <- asm _start, raw write(2)
zik-init: PID 1 entered, mounting /proc /sys /dev   <- early_diag(), stdout+stderr+console+ttyS0
  ZikriyonOS 32.0.0  —  Kernel: ZIKOS
  Linux 7.3.11-ZIKOS x86_64
zikriyon@ZIKOS:~$
```

## Notes

- The Rust userland is `#![no_std]` and calls the kernel through raw `syscall`
  instructions, so the binary is a static ELF with no interpreter and no libc.
  If the `x86_64-unknown-linux-musl` rust target is installed the build script
  uses it; otherwise the host target still produces the same static, freestanding ELF.
- No build artifacts (`build/`, `bzImage`, `initramfs.cpio.gz`, `*.iso`, `target/`) are committed.
- v1.1.0 fixed a stack-alignment bug at `_start`: the kernel enters with `RSP % 16 == 0`
  but the SysV C ABI expects `RSP % 16 == 8` on function entry, so `_start` is now a tiny
  `global_asm!` stub that does `and rsp, -16` before calling `zik_start` (needed for SSE
  `movaps` in the new built-ins).
