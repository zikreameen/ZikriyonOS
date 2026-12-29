# ZikriyonOS v5.8.0 — hardware test checklist (Desktop Edition)

Ye checklist HP EliteBook (Intel Core i7, 16 GB, Windows 11 Pro) + Oracle VirtualBox
(BIOS aur UEFI dono) ke liye hai. Har step ke saath expected result likha hai.

## 1. ISO boot (BIOS)

1. Naya VM: Name `ZikriyonOS`, Type Linux, Version **Other Linux (64-bit)**,
   ISO `ZikriyonOS-v5.8.0.iso`, Memory 2048 MB, Processors 2,
   **Do Not Add a Virtual Hard Disk**.
2. Settings: Enable EFI **Off**, Boot Order Optical first, Display VMSVGA 128 MB
   (3D Off), Audio Off.
3. Start -> GRUB menu -> **"ZikriyonOS 5.8.0 (Safe Console / nomodeset)"**.

Expected: banner (figlet ZikriyonOS), `zikriyon@ZIKOS:~$` prompt.

## 2. ISO boot (UEFI)

1. Same VM, Settings -> System -> Motherboard -> **Enable EFI = On**.
2. Start -> GRUB menu -> Safe Console entry.

Expected: same banner + prompt (v1.2.4+ me UEFI fix ho chuka hai).

## 3. Basic commands (dono modes)

```
uname                 -> Linux ZIKOS 7.3.11-ZIKOS #5 ... x86_64
lsblk                 -> sr0 (ISO)
free                  -> Mem: total/used/free/available
ps                    -> PID + command list
date                  -> local time (UTC+05:30, /etc/timezone se)
date -u               -> UTC
man ls                -> ls — list directory contents ...
zikfetch              -> ZIKOS logo + OS/kernel/shell/uptime/mem/host
hostname edge-pc1     -> prompt zikriyon@edge-pc1:~$
```

## 4. Disk test (VirtualBox)

VM band karo -> Settings -> Storage -> Controller SATA -> **Adds Hard Disk** ->
Create a New Disk -> **VDI, 64 MB** -> Start -> Safe Console:

```
lsblk                       -> sda 64 MiB
mkfs /dev/sda ext2          -> mkfs: ext2 on /dev/sda — 65536 blocks (1 KiB), 8 groups ...
mount /dev/sda /mnt ext4    -> mounted /dev/sda on /mnt (ext4)
echo hello > /mnt/a.txt ; cat /mnt/a.txt -> hello
cp /mnt/a.txt /mnt/b.txt ; mv /mnt/b.txt /mnt/c.txt
ls -l /mnt                  -> -rw-r--r-- 6 a.txt ...
stat /mnt/a.txt             -> Size/Mode/Inode/Modify
mkdir -p /mnt/x/y/z ; find *.txt /mnt -> /mnt/a.txt ...
rm -r /mnt/x ; df ; sync ; umount /mnt
```

## 5. Persistence test

```
passwd                      -> zikos -> newpass1 -> newpass1
persist                     -> 3 files saved to /mnt/etc
poweroff
```
VM ko dobara start karo -> `zik-init: persistent disk /dev/sda mounted at /mnt` ->
`login zikriyon` + `newpass1` -> Welcome. Purana password `zikos` -> incorrect.

## 6. Network test (VirtualBox NAT)

VM Settings -> Network -> Adapter 1 -> **NAT** (default):

```
netinfo                     -> eth0 ... mac 08:00:27:...
dhcp eth0                   -> dhcp: eth0 = 10.0.2.15 mask 255.255.255.0 router 10.0.2.2 dns 10.0.2.3
ping 10.0.2.2 3             -> 3 sent, 3 received
nslookup example.com        -> Address: ...
wget http://example.com/    -> 200 OK ... (HTTP only)
```

## 7. Keyboard

- Tab completion (`unam` + Tab -> `uname`)
- Up/Down history
- Ctrl+C cancel line, Ctrl+L clear, Ctrl+U erase line
- **Space dual-role**: tap = space; hold Space >= 180 ms + C/X/V = copy/cut/paste
  (`keymap show` se current mapping)

## 8. Shutdown

```
log hello                   -> log: wrote 'hello'
log                         -> timestamp + hello
poweroff                    -> filesystems unmounted, disks synced -> Power down
```

## 9. GUI (ZikD + ZikWM, Noor design)

```
gui                       -> ZikD desktop: rail, clock+date pill, 5 windows
fb info                   -> 1280x800 bpp 32 stride 5120
sendkey f1 / F1           -> launcher (Terminal, zos, Files, System, Settings, Editor, Calc, Quit)
Tab / arrows              -> focus / move the focused window
F5                        -> maximise;  F4 -> close;  drag title / corner -> move / resize
mouse right click         -> desktop context menu
gui                       -> terminal window: type uname + Enter -> output in the window
```

Settings window: Enter toggles — gui autostart on/off, timezone cycle, wallpaper
(Noor / Qamar / Sahar).

## 10. ZikDM login screen

```
zikdm on                  -> /etc/zikdm
gui                       -> ZikDM card: user zikriyon, password dots (password: zikos)
wrong password            -> "Incorrect password — try again"
zikdm off                 -> login screen off
```

## 11. setup (first-boot wizard)

```
setup                     -> hostname, timezone, gui autostart?, ZikDM login?
```

## 12. Desktop at boot

```
gui on                    -> /etc/autogui
mkfs /dev/sda ext2 ; mount /dev/sda /mnt ext4 ; persist ; poweroff
reboot                    -> zik-init restores /etc (passwd, zikrc, timezone, autogui, zikdm)
                          -> ZikD desktop opens by itself
```

## 13. Installer with partition table

```
install /dev/sda part     -> MBR + ESP (0xEF) partition 1 at LBA 2048 + FAT16 + 3 boot files
                          -> reboot with EFI on, boot from the disk (UEFI) -> prompt
```

## Result table

| # | Test | BIOS | UEFI |
|---|------|------|------|
| 1 | ISO boot -> prompt | | |
| 2 | uname / lsblk / free / ps | | |
| 3 | disk: mkfs ext2 + mount + file ops | | |
| 4 | persistence (passwd + persist + reboot) | | |
| 5 | dhcp + ping + nslookup + wget | | |
| 6 | keyboard (Tab, history, space chords) | | |
| 7 | clean poweroff | | |
