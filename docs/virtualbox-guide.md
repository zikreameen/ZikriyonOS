# ZikriyonOS in Oracle VirtualBox — runbook (v1.2.5)

Test ZikriyonOS on an HP EliteBook (Intel Core i7, 16 GB RAM, 475 GB, Windows 11 Pro)
with Oracle VirtualBox, in both **BIOS** and **UEFI** modes, from the
`ZikriyonOS-v1.2.4.iso` release asset.

## 1. Download

From the release page <https://github.com/zikreameen/ZikriyonOS/releases/tag/v1.2.4>:

| File | Size | Use |
|---|---|---|
| `ZikriyonOS-v1.2.4.iso` | ~26 MB | Boot in VirtualBox (BIOS + UEFI) — **this is the one you need** |
| `ZikriyonOS-v1.2.4-bzImage` | ~20 MB | Direct kernel boot (`-kernel`, Ventoy, EFI stub) |
| `ZikriyonOS-v1.2.4-initramfs.cpio.gz` | ~31 KB | Rust initramfs (zik-init + zik-sh) |

No VirtualBox Guest Additions are needed and none are supported (no package manager yet).

## 2. Create the VM (VirtualBox 7.x)

`New` → fill in:

| Setting | Value |
|---|---|
| Name | `ZikriyonOS` |
| Type / Version | Linux → **Other Linux (64-bit)** |
| ISO Image | `ZikriyonOS-v1.2.4.iso` |
| Memory size | **2048 MB** (4096 MB is fine) |
| Processors | **2–4 vCPU** |
| Hard disk | **Do not add a disk** (skip — the OS is live in RAM) |

Then `Settings`:

| Page | Setting | Value |
|---|---|---|
| System → Motherboard | Base Memory | 2048–4096 MB |
| System → Motherboard | **Enable EFI (special OSes only)** | **OFF = BIOS test**, **ON = UEFI test** |
| System → Motherboard | Boot Order | **Optical** first, then Hard Disk |
| Storage | Controller: IDE (or SATA) → Optical Drive | `ZikriyonOS-v1.2.4.iso` attached (live CD, tick **Live CD**) |
| Display | Graphics Controller | **VMSVGA** (default) or **VBoxSVGA**; Video memory 64–128 MB |
| Serial Ports → COM1 | Enable | Port Mode **Raw File** → path e.g. `C:\zikos-serial.log` (optional, captures `ttyS0`) |

> VirtualBox's VMSVGA is a VMware SVGA device (kernel driver `vmwgfx`), VBoxSVGA uses
> `vboxvideo` / VESA, and the QEMU-style `bochs` + `vesafb` drivers are also built in —
> all are `=y` in `kernel/zikos_defconfig`, so any of the three graphics controllers works.

## 3. Boot

1. Select the VM → **Start**.
2. GRUB menu appears for 10 seconds. In VirtualBox choose
   **“ZikriyonOS 1.2.1 (Safe Console / nomodeset)”** (see §5.1) — on real hardware the
   first entry, **“ZikriyonOS 1.2.1 (ZIKOS kernel 7.3.11)”**, is the default.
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

## 5.1 Known VirtualBox DRM issue (v1.2.0) and the fix (v1.2.4)

On VirtualBox 7.x / Windows 11 both graphics controllers failed when the kernel's
DRM guest drivers tried to bind, and the machine stopped with `reboot: System halted`
instead of reaching the shell:

| Controller | Kernel driver | Error seen |
|---|---|---|
| **VMSVGA** | `vmwgfx` | `drm:vmwgfx unsupported hypervisor` → `reboot: System halted` |
| **VBoxSVGA** | `vboxvideo` | `[drm:vbox_hw_init] *ERROR* vboxvideo: vbva_enable failed; hgsm_get_mode_hints failed: -5` → `reboot: System halted` |

Cause: VirtualBox is not a real VMware/VMware-SVGA hypervisor for `vmwgfx`, and
`vboxvideo`'s VBVA/host-mode-hint handshake fails on the VirtualBox 7 VBoxSVGA device.
When the DRM driver unbinds, the framebuffer console that zik-init was reading from is
torn down, the console read fails, and PID 1 halts (`reboot: System halted`).

**Fix (v1.2.4):** the ISO's GRUB menu now has a **Safe Console / nomodeset** entry
(`… console=tty0 console=ttyS0,115200 nomodeset quiet`) that stops any DRM driver from
binding, so the plain VGA/EFI text console is used and zik-init reaches
`zikriyon@ZIKOS:~$`. `zik-init` also retries a failed console read for a few seconds
before halting, instead of halting on the first error.

**What to do in VirtualBox:**

1. Boot the ISO and, in the GRUB menu (10 s), pick
   **“ZikriyonOS 1.2.1 (Safe Console / nomodeset)”**.
2. Or edit the default entry (`e` → add `nomodeset` to the `linux` line → `Ctrl+X`).
3. Keep the Display → Graphics Controller on **VMSVGA** (or VBoxSVGA) — with
   `nomodeset` both work, because no DRM driver binds.
4. You then get the banner and `zikriyon@ZIKOS:~$`; `lsblk`, `uptime`, `ps`, `free`,
   `mount`, `dmesg`, `hostname edge-pc1`, `poweroff` all work as documented.

There is no 3D acceleration and no ZIKOS boot logo in Safe Console mode — that is
expected: `nomodeset` keeps the firmware/VGA text console. On real hardware
(i915 / amdgpu) the default entry is used and the logo renders.

## 5.2 v1.2.4 — PID 1 no longer halts silently

If VirtualBox reaches `Run /init as init process` and then `Synchronizing SCSI cache` →
`reboot: System halted` with no prompt, the console could not be read. v1.2.4 makes
zik-init report that instead of exiting quietly:

- mounts `/dev` (devtmpfs), `/proc`, `/sys` and prints the errno of any failed mount;
- creates `/dev/console` (5:1) and `/dev/null` (1:3) itself if devtmpfs did not;
- attaches fd 0/1/2 to `/dev/console` (falls back to `/dev/tty0`, `/dev/ttyS0`);
- on a failed stdin read prints
  `zik-init: stdin read failed (0 = EOF, <0 = errno): <code>`,
  re-attaches the console (3 tries) and only then halts, after
  `zik-init: no usable console after 3 retries — last stdin error: <code>`;
- every diagnostic goes to stdout, `/dev/console` **and** `/dev/ttyS0`, so it shows on
  screen and in the COM1 serial log.

If you still see a halt, read the last `zik-init:` line: `<code> 0` means EOF (no console
device), a negative number is the errno (for example `-6` = ENXIO, `-19` = ENODEV).
Use the **Safe Console / nomodeset** entry first — it keeps the VGA/EFI text console.

## 5.3 v1.2.4 — early PID 1 markers, hold loop, no SELinux / W^X noise

The HP EliteBook captures of v1.2.2 showed `VFS: Finished mounting rootfs on nullfs`,
`CPA detected W^X violation: … 0xffffffffc0200000 - 0xffffffffc0200fff`,
`SELinux: Initializing.`, then `Run /init as init process` → `[sda] Synchronizing SCSI
cache` → `reboot: System halted` with no prompt and no error text.

v1.2.4 changes:

- **First instruction markers.** `_start` now does a raw `write(2)` of
  `zik-init: _start reached (PID 1)` on fd 1 and fd 2 *before any Rust code runs*, and
  the first Rust function `early_diag()` writes
  `zik-init: PID 1 entered, mounting /proc /sys /dev` to stdout, stderr, `/dev/console`
  and `/dev/ttyS0`. If the first line never appears, the kernel did not reach `/init`
  (exec failure); if only the first appears, zik-init died before mounting.
- **Hold loop instead of `reboot: System halted`.** On a console failure or a panic,
  zik-init prints the reason and then sleeps forever (`nanosleep` loop) — it no longer
  calls `reboot(RB_HALT_SYSTEM)`, so the kernel does not print
  `reboot: System halted` and the message stays on screen / in the serial log.
- **Kernel config.** `CONFIG_DEBUG_WX` is now **off** (it was the source of the
  `CPA detected W^X violation` warning — a debug check, not a fault) and
  `CONFIG_SECURITY_SELINUX` is **off** (`SELinux: Initializing.` gone; ZikriyonOS has no
  SELinux policy). `CONFIG_STRICT_KERNEL_RWX=y` stays on — it is normal hardening and
  not a fault source.
- `/init` was re-verified as a real static ELF: `ELF 64-bit LSB executable, x86-64,
  statically linked, stripped`, no `INTERP`, no dynamic section; `/bin/zik-sh` is the
  same binary (zik-sh is built into zik-init — no fork/exec is ever done, so there is no
  exec errno to report).

## 5.4 v1.2.4 — UEFI boot fixed (VirtualBox "Enable EFI" / OVMF)

v1.2.3's ISO booted in BIOS mode but **not** in UEFI mode: the El Torito EFI boot entry
pointed at the raw `BOOTX64.EFI` file, and the firmware rejected it
(`BdsDxe: failed to load Boot0001 "UEFI ... DVD-ROM" ...: Not Found`). With
"Enable EFI (special OSes only)" ticked in VirtualBox the VM therefore never started.

v1.2.4 fixes the UEFI path:

- the EFI boot entry now points at **`efi.img`** — a 4 MB FAT image that holds
  `/EFI/BOOT/BOOTX64.EFI` (built with mtools `mformat`/`mmd`/`mcopy`), which is what
  OVMF and VirtualBox's EFI firmware expect;
- `grub.cfg` starts with `search --no-floppy --set=root --file /boot/bzImage`
  (the standalone UEFI GRUB starts on `(memdisk)`, so it has to find the ISO first);
- `grub.cfg` loads `all_video` and sets `gfxpayload=text`, otherwise UEFI GRUB stops
  with `error: no suitable video mode found.` before handing over to the kernel.

Verified in QEMU with OVMF (`docs/qemu-boot-test-v1.2.4-uefi.txt`): GRUB menu → banner →
`zikriyon@ZIKOS:~$` → `uname` → `7.3.11-ZIKOS` → clean `poweroff`; BIOS mode still works
(default and Safe Console entries).

**In VirtualBox, either mode now works:** Enable EFI off (BIOS) or on (UEFI) — pick the
**Safe Console / nomodeset** entry in the GRUB menu in both cases.

## 5.5 VM status "Aborted" — the VM never starts (VirtualBox, not the ISO)

If the VirtualBox Manager shows the VM as **Aborted** (a red "Aborted" under the machine
name) and no window ever opens, VirtualBox's own process died **before** the guest ran:
the ISO is not involved. The same ISO boots in QEMU BIOS and QEMU UEFI (OVMF) — see
`docs/qemu-boot-test-v1.2.4-uefi.txt`.

Common causes on Windows 11 and the fix for each:

| Cause | Message in the error dialog / VBox.log | Fix |
|---|---|---|
| Hyper-V / WSL2 / Memory Integrity (Core Isolation) is on, so VT-x is not given to VirtualBox | `VT-x is not available (VERR_VMX_NO_VMX)`, `Not in a hypervisor partition (HVP=0)`, `VERR_SUPDRV_NO_RAW_MODE_HYPER_V_ROOT` | Windows Features → untick **Hyper-V**, **Virtual Machine Platform**, **Windows Hypervisor Platform** → reboot. Settings → Privacy & security → Windows Security → Device security → Core isolation → **Memory integrity = Off** → reboot. Or use VirtualBox 7.1.x, which can run on the Hyper-V API. |
| VirtualBox 6.x on Windows 11 24H2 | `VERR_VMX_MSR_ALL_VMX_DISABLED` / crash at start | Install the latest **VirtualBox 7.1.x** (and its Extension Pack is not needed) |
| 3D acceleration on with VMSVGA | Guru Meditation / Aborted at start | Display → **3D Acceleration = Off**, Video Memory 128 MB, Graphics Controller **VMSVGA** |
| EFI on with an old VirtualBox | Aborted before the firmware | First test with **Enable EFI = Off** (BIOS). v1.2.4+ also boots UEFI, but BIOS is the simpler first run |
| Audio controller | `VERR_*` audio / Aborted | Audio → **Enable Audio = Off** |
| Too much RAM / vCPU for the host | allocation error | 2048 MB (max 4096), 2 vCPU (max 4) |
| Host memory / antivirus blocking VirtualBox | `VERR_NEM_*`, `VERR_SUPLIB_*` | Close other VMs, allow VirtualBox in the antivirus, reboot |

How to read the real reason: VirtualBox Manager → select **ZikriyonOS** → right-click →
**Show Log** (or `%USERPROFILE%\.VirtualBox\VMs\ZikriyonOS\Logs\VBox.log`), the last
20 lines carry the `VERR_...` code.
### Still "Aborted" after turning Hyper-V off?

Turning Hyper-V off in Windows Features is not enough by itself:

1. **Reboot** (full restart). Then force it off for good in an admin PowerShell:
   `bcdedit /set hypervisorlaunchtype off` → reboot.
2. **Core isolation → Memory integrity** is a separate switch (Windows Security → Device
   security). Turn it **Off** and reboot — it keeps VT-x locked even with Hyper-V off.
3. Check the VirtualBox version (Help → About): use **7.1.x**. 6.x / 7.0.x abort on
   Windows 11 24H2.
4. BIOS: **Intel Virtualization Technology (VT-x) = Enabled** (HP EliteBook: F10 at boot →
   Security / System Options → Virtualization Technology).
5. Verify in PowerShell: `systeminfo | findstr /i "Hyper-V"` — it must NOT say
   "A hypervisor has been detected".
6. Look at the exact message: when the VM aborts, VirtualBox shows a dialog
   ("Failed to open a session for the virtual machine ZikriyonOS" + a `VERR_...` code).
   The code names the cause: `VERR_VMX_NO_VMX` = VT-x still not free;
   "terminated unexpectedly during startup with exit code 1 (0x1)" = hardening
   (`VBoxHardening.log`, usually antivirus); `VERR_NEM_NOT_AVAILABLE` = Hyper-V
   leftovers.
7. Try starting it from a command prompt to see the error:
   `"C:\Program Files\Oracle\VirtualBox\VBoxManage.exe" startvm ZikriyonOS`


### Recommended VM settings (a clean first run)

| Page | Setting | Value |
|---|---|---|
| Name | — | `ZikriyonOS` |
| Type / Version | — | Linux / **Other Linux (64-bit)** |
| ISO Image | — | `ZikriyonOS-v1.2.4.iso` |
| Memory size | — | **2048 MB** (4096 max) |
| Processors | — | **2** (4 max) |
| Hard disk | — | **Do not add a disk** |
| System → Motherboard | Enable EFI | **Off** for the first test (on = UEFI, also supported) |
| System → Motherboard | Boot Order | **Optical** first |
| Storage | Controller IDE → Optical Drive | the ISO attached, **Live CD** ticked |
| Display | Graphics Controller | **VMSVGA** |
| Display | Video Memory | **128 MB** |
| Display | 3D Acceleration | **Off** |
| Audio | Enable Audio | **Off** |
| USB | — | leave default (USB 1.1), nothing attached |
| Network | Adapter 1 | NAT (optional — the OS has no network stack yet) |
| Serial Ports | COM1 | disabled (or Raw File for a log) |

Then **Start** → GRUB menu (10 s) → pick **"ZikriyonOS 1.2.4 (Safe Console / nomodeset)"**
→ banner + `zikriyon@ZIKOS:~$`.

## 5.6 v1.2.5 — blank screen after "Run /init as init process" (console= order)

v1.2.4 stopped right after `Run /init as init process` with a blinking cursor and no
prompt on the VirtualBox screen. The kernel was fine: with
`console=tty0 console=ttyS0,115200` the **last** `console=` becomes `/dev/console`, so
zik-init's banner, prompt and command output all went to **ttyS0** — which is the
`C:\zikos-serial.log` file when COM1 is enabled — and nothing reached the screen.

v1.2.5 fixes it:

- GRUB entries now pass `console=ttyS0,115200 console=tty0` — **tty0 (screen + keyboard)
  is `/dev/console`**, the serial console still gets every kernel message;
- zik-init reads `/sys/class/tty/console/active` to see which console is preferred and
  **tees its output to the other one** (`/dev/tty0` and `/dev/ttyS0`), so the banner,
  prompt and command output appear on the screen AND in the serial log — printed once
  per console, no duplicates;
- input is **polled on both** `/dev/console` (keyboard) and `/dev/ttyS0`, so typing
  works on the screen keyboard and over the serial line.

So: if your serial log has the banner but the screen only shows the kernel log, that was
v1.2.4 and older — use v1.2.5.

## 5.7 v1.4.0 — disks, FAT16 and file tools

- New zik-sh builtins: `touch`, `cp`, `mv`, `mkfs DEVICE` (writes a FAT16 filesystem on a
  block device), `mount DEV DIR [fstype]` (default `vfat`), `umount DIR`, and simple
  `cmd > FILE` redirection.
- `/etc/zikrc` rc hook: zik-init runs its lines before zik-sh starts.
- To try it in VirtualBox: add a small virtual disk (Storage → Controller: SATA or IDE →
  **Add Hard Disk → Create new disk → VDI, 64 MB**), boot, then:

  ```
  lsblk                 # vda = your disk (sr0 = the ISO)
  mkfs /dev/vda         # FAT16
  mount /dev/vda /mnt
  echo hello > /mnt/a.txt
  cat /mnt/a.txt
  cp /mnt/a.txt /mnt/b.txt
  mv /mnt/b.txt /mnt/c.txt
  ls /mnt
  rm /mnt/c.txt
  umount /mnt
  ```

## 5.8 v1.8.0 — install ZikriyonOS to a virtual disk (UEFI boot)

Boot the ISO, add a 64 MB disk (see §5.7), then in the shell:

```
lsblk                  # sr0 = the ISO, sda/vda = your disk
install /dev/sda       # FAT16 + /boot/bzImage + /boot/initramfs.cpio.gz + /EFI/BOOT/BOOTX64.EFI
poweroff
```

Then in VirtualBox: Settings → Storage → **detach the ISO**, System → Motherboard →
**Enable EFI = ON**, Boot Order → **Hard Disk** first → Start. The firmware loads
`\EFI\BOOT\BOOTX64.EFI` (GRUB standalone) from the disk, which finds `/boot/bzImage`
and boots ZikriyonOS from the disk (no ISO needed). Pick the *Safe Console / nomodeset*
entry in the GRUB menu as usual.

Notes: the disk is a single FAT16 volume (superfloppy, no partition table) and the
install is UEFI-only — BIOS boot from disk needs a BIOS bootloader, which the ISO does
not ship. Re-running `install` re-formats the disk.

## 5.9 v1.9.0 — ext2 filesystem

`mkfs DEVICE ext2` writes an ext2 filesystem (1 KiB blocks, 8 groups per 64 MB, 1024
inodes per group, backup superblocks in every group, FILETYPE directory entries); the
kernel's ext4 driver mounts it:

```
mkfs /dev/sda ext2        → mkfs: ext2 on /dev/sda — 65536 blocks (1 KiB), 8 groups, 8192 inodes, ...
mount /dev/sda /mnt ext4  → mounted /dev/sda on /mnt (ext4)
echo hello > /mnt/a.txt ; cat /mnt/a.txt ; ls -l /mnt ; stat /mnt/a.txt ; df ; umount /mnt
```

`mkfs DEVICE` (no second word) still writes FAT16 as before.

## 5.10 v1.11.0 — spacebar dual-role keymap

Tap Space -> a normal space. Hold Space (>= 180 ms) then C / X / V -> copy / cut / paste
of the current line (line clipboard). Ctrl+C is unchanged (cancel the line).

Tune it in `/etc/zikrc`:

```
keymap spacehold 180
keymap copy c
keymap cut x
keymap paste v
```

`keymap show` prints the current mapping. Fast typing keeps working: if the next key
arrives before the threshold, it is a plain space plus that key.

## 5.11 v1.12.0 — pipes

`cmd1 | cmd2` feeds the output of one command to the next (grep / head / tail / wc / cat),
up to 4 stages:

```
dmesg | grep usb
ls /etc | wc
cat /etc/os-release | head -n 3
ls /etc | cat | wc
```

## 5.12 v1.13.0 — shell variables and aliases

```
set NAME zikriyon         # set a variable
echo hello $NAME          # hello zikriyon
set                       # list variables
unset NAME
alias ll=ls -l            # alias
alias greet=echo welcome to
greet ZikriyonOS          # welcome to ZikriyonOS
alias                     # list aliases
unalias greet
```

Defaults come from `/etc/zikrc`: `set OS ZikriyonOS`, `set VERSION 1.13.0`, `alias ll=ls -l`.

## 5.13 v1.14.0 — networking (netinfo, ifconfig, ping)

```
netinfo                                # interfaces: state, mtu, mac (/sys/class/net)
ifconfig eth0 10.0.2.15 255.255.255.0  # set IPv4 + netmask, bring the link up
ping 10.0.2.2 3                        # ICMP echo (raw socket; kernel does ARP/routing)
```

VirtualBox NAT and QEMU user-mode network both use 10.0.2.0/24 with gateway 10.0.2.2, so
`ifconfig eth0 10.0.2.15 255.255.255.0` works in both. The NIC must exist in the VM
(Settings → Network → Adapter 1, NAT; in QEMU: `-nic user,model=virtio-net-pci`).

## 5.14 v1.15.0 — DNS (nslookup) and zikfetch

```
ifconfig eth0 10.0.2.15 255.255.255.0   # first, bring the NIC up
nslookup example.com                    # DNS A lookup via UDP, server from /etc/resolv.conf
nslookup google.com 10.0.2.3            # or name a server explicitly
zikfetch                                # ZikriyonOS system info with the ZIKOS wordmark
```

`/etc/resolv.conf` ships with `nameserver 10.0.2.3` (QEMU user-net and VirtualBox NAT).

## 5.15 v1.16.0 — ls -R, find, edit

```
ls -R /etc                 # recursive listing
find *.txt /mnt            # recursive name search (glob * and ?)
find x.txt                 # from the current directory
edit /mnt/notes.txt        # tiny line editor
   first line              # type lines (appended)
   second line
   .                       # '.' saves and quits
cat /mnt/notes.txt
```

Editor commands: `.` save+quit, `:w` write, `:p` print, `:q` quit without saving.

## 5.16 v1.17.0 — DHCP client

```
dhcp eth0        # DISCOVER -> OFFER -> REQUEST -> ACK; sets IPv4/mask, prints router/dns/lease
ping 10.0.2.2   # works right after
nslookup example.com
```

`dhcp` brings the link up itself (IFF_UP) and uses a UDP broadcast socket, so no manual
`ifconfig` is needed. Works with QEMU user-mode network and VirtualBox NAT (both DHCP).

## 5.17 v1.18.0 — TCP + wget

```
dhcp eth0                                 # get an IP first
wget http://example.com/ /tmp/index.html  # HTTP/1.0 GET -> file
wget http://example.com/                  # or print the body
```

`wget` opens a TCP socket, resolves the host with DNS (`/etc/resolv.conf`), sends
`GET PATH HTTP/1.0`, checks the status (200 only), and writes the body. HTTP only
(no TLS). In VirtualBox NAT the guest reaches the host at 10.0.2.2.

## 5.18 v1.19.0 — shell control flow

```
for x in a b c; do echo item $x; done
if true; then echo yes; else echo no; fi
if false; then echo yes; else echo no; fi
grep zzz /etc/os-release; echo status $?     # -> status 1
echo one; echo two; echo three               # ; runs several commands
source /tmp/script.zik                        # run a script file
```

Exit status: `$?` is 0 on success and 1 on failure (grep with no match, ping with no
reply, wget error, cat/touch/mkdir/rm/cp errors). `true` / `false` set it directly.
Note: no quoting yet — a `;` always splits commands.

## 5.19 v1.20.0 — users and login

```
whoami                 # current user (default: zikriyon)
id                     # uid=1000(zikriyon) gid=1000(zikriyon)
users                  # names from /etc/passwd
login zikriyon         # asks for the password (zikos by default)
su root                # switch user (password: root)
passwd                 # change your password (asks current, new, retype)
cat /etc/passwd        # name:hash:uid:gid:home
```

Passwords are stored as an FNV-1a 64-bit hash (hex) in `/etc/passwd` — enough for a
terminal OS milestone, not a secure KDF. The password prompt does not echo.

## 5.20 v1.21.0 — persistence (disk se /etc load)

```
mkfs /dev/sda ext2              # ya: mkfs /dev/sda      (FAT16)
mount /dev/sda /mnt ext4
persist                         # /etc/passwd, /etc/zikrc, /etc/resolv.conf -> /mnt/etc
poweroff
```

Agla boot: zik-init pehla mountable disk (ext4/vfat) dhoondh ke /mnt pe mount karta hai,
`/mnt/etc/passwd` ko `/etc/passwd` me restore karta hai aur `/mnt/etc/zikrc` chalata hai —
matlab `passwd` se badla password reboot ke baad bhi rehta hai. `restore` se aaj hi wapas
load kar sakte ho.

## 5.21 v1.22.0 — timezone, log, man, clean shutdown

```
cat /etc/timezone     # +05:30
date                  # local time (UTC + offset)
date -u               # UTC
man ls                # one-line help for a builtin (54 entries)
log hello world       # append to /var/log/zikos.log
log                   # show the log
poweroff              # unmounts /mnt, logs the shutdown, syncs, powers off
```

## 6. Troubleshooting

| Symptom | Fix |
|---|---|
| “FATAL: No bootable medium found” | ISO not attached, or Boot Order does not have Optical first |
| EFI shell prompt (`Shell>`) | EFI is on but the ISO EFI entry was not used: check Storage → the ISO is attached and Boot Order → Optical |
| `BdsDxe: failed to load ... DVD-ROM ...: Not Found` (UEFI) | v1.2.3 and older had a raw EFI binary as the El Torito EFI image — use v1.2.4+ (FAT `efi.img`) |
| `error: no suitable video mode found.` (UEFI GRUB) | v1.2.3 and older lacked `gfxpayload=text` — use v1.2.4+ |
| Black screen after GRUB | Display → change Graphics Controller between VMSVGA / VBoxSVGA; enable 3D off |
| VM shows **Aborted** and never opens a window | VirtualBox host-side failure (VT-x / Hyper-V / 3D / EFI) — see §5.5; the ISO is not the cause |
| `drm:vmwgfx unsupported hypervisor` + `reboot: System halted` | VMSVGA without `nomodeset` — boot the **Safe Console / nomodeset** GRUB entry (§5.1) |
| `[drm:vbox_hw_init] *ERROR* vboxvideo: vbva_enable failed; hgsm_get_mode_hints failed: -5` + `reboot: System halted` | VBoxSVGA without `nomodeset` — boot the **Safe Console / nomodeset** GRUB entry (§5.1) |
| Boot stops at “Run /init as init process” | initramfs not attached — the ISO bundles it; rebuild the ISO with `scripts/pack-iso.sh` |
| Serial log empty | COM1 not enabled, or `console=ttyS0,115200` not in the GRUB line (the default entry has it) |
| `Run /init as init process` → `Synchronizing SCSI cache` → `reboot: System halted` | console read failed; v1.2.4 prints `zik-init: stdin read failed … : <errno>` to screen + ttyS0 — boot the **Safe Console / nomodeset** entry (§5.1) |
| `zik-init: cannot open /dev/console (tried console, tty0, ttyS0): <code>` | no usable console device: enable COM1 or use the Safe Console entry |
| No `zik-init: _start reached (PID 1)` line after `Run /init as init process` | the kernel could not exec `/init` — check the initramfs (`init` is a static ELF, mode 0755) |
| `zik-init: _start reached` appears, nothing else | zik-init died before mounting — re-check the binary / initramfs |
| Kernel log ends at `Run /init as init process`, screen blank, but `C:\zikos-serial.log` has the banner | v1.2.4 and older: `console=` order made ttyS0 the `/dev/console` — use v1.2.5 |
| Machine sits idle after a `zik-init:` line | v1.2.4 hold loop: the reason is on screen and in the COM1 log (no `reboot: System halted`) |
| No network | expected: the userland has no network stack yet |

## 7. Rebuilding the ISO yourself

```bash
scripts/build-userland.sh          # Rust zik-init -> initramfs/init
initramfs/build-initramfs.sh       # -> initramfs/initramfs.cpio.gz
scripts/build-kernel.sh            # Linux 7.3.11 LTS + ZIKOS patch -> build/linux/arch/x86/boot/bzImage
scripts/pack-iso.sh 1.2.1          # -> build/ZikriyonOS-v1.2.4.iso (BIOS + UEFI)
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

## 9. v6.0.1 — VirtualBox me GUI (ZikD desktop) ke liye entry

VirtualBox ka default display **VMSVGA** hai: vmwgfx DRM driver VirtualBox ke andar
load nahi hota ("drm:vmwgfx unsupported hypervisor") — isliye v1.2.4 se **Safe Console
(nomodeset)** entry hai, par usme sirf text console hota hai (koi /dev/fb0 nahi) —
toh `gui` (ZikD desktop) nahi khulta.

**v6.0.1 me GRUB menu me naya entry hai:**

```
ZikriyonOS 6.0.1 (VirtualBox / safe graphics 1280x800)
```

Ye entry `set gfxpayload=1280x800x32` (GRUB VBE/GOP se 1280x800 framebuffer mode set)
+ `nomodeset` (DRM drivers off) karta hai → **vesafb (BIOS) / efifb (UEFI)** /dev/fb0
ka owner banta hai. Iske baad:

```
fb info     -> fb: 1280x800 bpp 32 stride 5120
gui         -> ZikD desktop (ZikWM, Noor) — launcher, windows, terminal, files ...
```

**Kya choose karein:**

| VM setting | GRUB entry |
|---|---|
| Display VMSVGA (default) | **VirtualBox / safe graphics 1280x800** (GUI ke liye) |
| Display VMSVGA + sirf terminal | Safe Console / nomodeset |
| Display VBoxSVGA / VBoxVGA + 3D off | default entry (bochs DRM) bhi try kar sakte ho |
| Real hardware (Intel/AMD) | default entry (i915 / amdgpu) |

Agar `gui` bole "cannot open /dev/fb0" — iska matlab galat entry se boot hua; reboot
karke GRUB menu se **VirtualBox / safe graphics 1280x800** chuno.
