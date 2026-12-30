# ZikriyonOS 23.0.0 — Windows 11 feel batch 14: installer wizard GUI

## Naya

- **Installer wizard (F8)**: GUI panel jo batata hai:
  - Disk `/dev/vda` -> MBR partition table + ESP (0xEF) at LBA 2048
  - kya likha jayega: bzImage, initramfs, BOOTX64.EFI, grub.cfg, BIOS boot code + core.img
  - **Enter** = install chalu (`install /dev/vda part` via run_capture, output panel me lines)
  - **Esc** = band; install ke baad reboot -> BIOS aur UEFI dono se disk boot
- (Console me `install /dev/vda part` pehle jaise chalta hai.)

## Verify (QEMU)

- BIOS smoke 35/35, GUI smoke all passed
