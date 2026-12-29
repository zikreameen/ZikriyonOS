# ZikriyonOS in Oracle VirtualBox — runbook (v1.2.0)

Test ZikriyonOS on an HP EliteBook (Intel Core i7, 16 GB RAM, 475 GB, Windows 11 Pro)
with Oracle VirtualBox, in both **BIOS** and **UEFI** modes, from the
`ZikriyonOS-v1.2.0.iso` release asset.

## 1. Download

From the release page <https://github.com/zikreameen/ZikriyonOS/releases/tag/v1.2.0>:

| File | Size | Use |
|---|---|---|
| `ZikriyonOS-v1.2.0.iso` | ~26 MB | Boot in VirtualBox (BIOS + UEFI) — **this is the one you need** |
| `ZikriyonOS-v1.2.0-bzImage` | ~20 MB | Direct kernel boot (`-kernel`, Ventoy, EFI stub) |
| `ZikriyonOS-v1.2.0-initramfs.cpio.gz` | ~14 KB | Rust initramfs (zik-init + zik-sh) |

No VirtualBox Guest Additions are needed and none are supported (no package manager yet).

## 2. Create the VM (VirtualBox 7.x)

`New` → fill in:

| Setting | Value |
|---|---|
| Name | `ZikriyonOS` |
| Type / Version | Linux → **Other Linux (64-bit)** |
| ISO Image | `ZikriyonOS-v1.2.0.iso` |
| Memory size | **2048 MB** (4096 MB is fine) |
| Processors | **2–4 vCPU** |
| Hard disk | **Do not add a disk** (skip — the OS is live in RAM) |

Then `Settings`:

| Page | Setting | Value |
|---|---|---|
| System → Motherboard | Base Memory | 2048–4096 MB |
| System → Motherboard | **Enable EFI (special OSes only)** | **OFF = BIOS test**, **ON = UEFI test** |
| System → Motherboard | Boot Order | **Optical** first, then Hard Disk |
| Storage | Controller: IDE (or SATA) → Optical Drive | `ZikriyonOS-v1.2.0.iso` attached (live CD, tick **Live CD**) |
| Display | Graphics Controller | **VMSVGA** (default) or **VBoxSVGA**; Video memory 64–128 MB |
| Serial Ports → COM1 | Enable | Port Mode **Raw File** → path e.g. `C:\zikos-serial.log` (optional, captures `ttyS0`) |

> VirtualBox's VMSVGA is a VMware SVGA device (kernel driver `vmwgfx`), VBoxSVGA uses
> `vboxvideo` / VESA, and the QEMU-style `bochs` + `vesafb` drivers are also built in —
> all are `=y` in `kernel/zikos_defconfig`, so any of the three graphics controllers works.

## 3. Boot

1. Select the VM → **Start**.
2. GRUB menu appears for 3 seconds → choose
   **“ZikriyonOS 1.2 (ZIKOS kernel 7.3.11)”** (or let it auto-boot).
3. You should see the ZIKOS boot logo, then:

```
  ZikriyonOS 1.2  —  Kernel: ZIKOS
  Linux 7.3.11-ZIKOS x86_64
  PID 1: zik-init (Rust, static, no BusyBox)
  Type 'help' for the built-in commands.

zikriyon@ZIKOS:~$
```

## 4. Things to try inside the shell

```
uname            # Linux ZIKOS 7.3.11-ZIKOS #3 ... x86_64
lsblk            # block devices: sr0 = the VirtualBox optical drive with the ISO
uptime           # up 0 days, 00:01:23   (from /proc/uptime)
free             # memory from /proc/meminfo
mount            # /dev (devtmpfs), /proc, /sys, /
ps               # processes from /proc/<pid>/comm
dmesg            # kernel ring buffer (syslog READ_ALL)
hostname edge-pc1   # prompt becomes zikriyon@edge-pc1:~$
help             # all built-ins
poweroff         # ACPI power off (also: reboot, exit)
```

## 5. BIOS vs UEFI checklist

| Mode | VirtualBox setting | What you should see |
|---|---|---|
| BIOS | Enable EFI **off** | GRUB menu from the ISO's El Torito BIOS entry → ZikriyonOS banner |
| UEFI | Enable EFI **on** | VirtualBox EFI firmware loads `\EFI\BOOT\BOOTX64.EFI` from the ISO → same GRUB menu |

The ISO is hybrid: it carries an El Torito **BIOS** image (`boot/grub/i386-pc/eltorito.img`)
and an **EFI** image (`/EFI/BOOT/BOOTX64.EFI`, a GRUB standalone with the same `grub.cfg`).
The kernel also has `CONFIG_EFI_STUB=y`, so `bzImage` itself can be started from an EFI shell.

## 6. Troubleshooting

| Symptom | Fix |
|---|---|
| “FATAL: No bootable medium found” | ISO not attached, or Boot Order does not have Optical first |
| EFI shell prompt (`Shell>`) | EFI is on but the ISO EFI entry was not used: check Storage → the ISO is attached and Boot Order → Optical |
| Black screen after GRUB | Display → change Graphics Controller between VMSVGA / VBoxSVGA; enable 3D off |
| Boot stops at “Run /init as init process” | initramfs not attached — the ISO bundles it; rebuild the ISO with `scripts/pack-iso.sh` |
| Serial log empty | COM1 not enabled, or `console=ttyS0,115200` not in the GRUB line (the default entry has it) |
| No network | expected: the userland has no network stack yet |

## 7. Rebuilding the ISO yourself

```bash
scripts/build-userland.sh          # Rust zik-init -> initramfs/init
initramfs/build-initramfs.sh       # -> initramfs/initramfs.cpio.gz
scripts/build-kernel.sh            # Linux 7.3.11 LTS + ZIKOS patch -> build/linux/arch/x86/boot/bzImage
scripts/pack-iso.sh 1.2.0          # -> build/ZikriyonOS-v1.2.0.iso (BIOS + UEFI)
```

`pack-iso.sh` needs `xorriso`, `grub-mkrescue`, `grub-mkstandalone`,
`grub-pc-bin` and `grub-efi-amd64-bin` (Ubuntu/Debian:
`apt-get install grub-pc-bin grub-efi-amd64-bin grub-common xorriso mtools`).

## 8. CI note (commit 023e039)

The GitHub Actions userland job builds the crate with the **host target**
(`cargo build --release`), not `x86_64-unknown-linux-musl`: rustc force-links that
target's self-contained `crt1.o`, which also defines `_start` and clashes with the
kernel's own entry stub. The crate is `#![no_std]` and links with
`-nostdlib -nostartfiles -static`, so the output is the same static, libc-free ELF
either way — CI still verifies `file` says “statically linked” and that there is no
`INTERP` segment or `NEEDED` entry.
