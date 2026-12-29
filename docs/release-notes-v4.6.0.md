# ZikriyonOS 4.6.0 — boot pe desktop (gui on + persist) + date pill

## Naya

- **Desktop autostart persists across reboots** — `persist` ab `/etc/autogui` aur
  `/etc/timezone` bhi save karta hai; boot pe zik-init `/mnt/etc/autogui` restore karke
  `gui` chalata hai → machine seedha Noor desktop pe khulti hai.
- **Clock pill me date** — top pill: `22:48  29 Dec` (IST).
- persist/restore list: passwd, zikrc, resolv.conf, timezone, autogui (5 files).

## Verify (QEMU, 64 MB virtio disk, do boots)

- BOOT 1: `gui on` → `mkfs /dev/vda ext2` → `mount /dev/vda /mnt ext4` → `persist` (5 files)
- BOOT 2: `zik-init: persistent disk /dev/vda mounted at /mnt`, restored passwd/autogui/timezone
  → `ZikD: display server starting` → desktop (docs/zikd-boot-autostart-v4.6.0.png)
- transcript: docs/qemu-boot-test-v4.6.0.txt
