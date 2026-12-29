# ZikriyonOS 5.9.0 — BIOS disk boot (MBR boot code + GRUB i386-pc core)

## Naya

- **`install DEVICE part` ab BIOS + UEFI dono se boot hota hai**:
  - MBR me GRUB ka `boot.img` code (446 bytes, partition table bytes 446..512 wahi rehte hain)
  - `core.img` (i386-pc GRUB core, ~159 KB) LBA 1 pe — diskboot blocklist: start 2,
    len = core sectors, load segment 0x820 (grub-mkimage khud bharta hai)
  - `core.img` ka prefix `(hd0,msdos1)/boot/grub` -> installer `/boot/grub/grub.cfg`
    ESP pe copy karta hai (4th file)
- **ISO me BIOS boot images**: `pack-iso.sh` ab `/boot/grub/bios/boot.img` +
  `core.img` (grub-mkimage -O i386-pc, modules: biosdisk part_msdos fat search
  search_fs_file configfile normal linux gzio test echo ls help all_video vbe
  video_bochs video_cirrus minicmd) build karta hai.
- `install DEVICE` (bina part) — pehle jaisa FAT16 superfloppy (UEFI-only).
- UEFI path waisa hi: ESP (0xEF) + `/EFI/BOOT/BOOTX64.EFI` (part_msdos module UEFI GRUB me).

## Verify (QEMU, 64 MB virtio disk)

- BOOT 1: `install /dev/vda part` -> MBR + ESP + 4 files + BIOS boot code + core.img
- BOOT 2a (SeaBIOS): `Booting from Hard Disk` -> GRUB -> kernel -> prompt  ✓
- BOOT 2b (OVMF UEFI): GRUB -> kernel -> prompt  ✓
- transcript: docs/qemu-boot-test-v5.9.0.txt
