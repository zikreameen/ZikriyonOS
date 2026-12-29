# ZikriyonOS 5.7.0 — partition-table installer (MBR + ESP)

## Naya

- **`install DEVICE part`** — superfloppy ke bajaye asli partition table:
  - MBR likhta hai: partition 1 = type **0xEF (EFI System Partition)**, start **LBA 2048**,
    size = disk ka baaki hissa; boot signature 0x55AA
  - `BLKRRPART` (ioctl 0x125F) se kernel partition table re-read karta hai -> `/dev/vda1`
  - FAT16 us partition ke offset pe format hota hai (`format_fat16_at(dev, base, total)` —
    boot sector me hidden sectors = start LBA)
  - wahi 3 files copy: `/boot/bzImage`, `/boot/initramfs.cpio.gz`, `/EFI/BOOT/BOOTX64.EFI`
- **`install DEVICE`** (bina `part`) — pehle jaisa FAT16 superfloppy (UEFI-only).
- **GRUB fix**: `grub-mkstandalone` me `--modules="part_msdos part_gpt"` add kiya —
  pehle GRUB sirf `(hd0)` dekhta tha, `(hd0,msdos1)` nahi (search fail -> "no such device").

## Verify (QEMU, 64 MB virtio disk)

- BOOT 1: `install /dev/vda part` -> MBR + ESP + files copied
- BOOT 2 (disk only, OVMF UEFI): GRUB `(hd0,msdos1)` -> kernel -> prompt -> `uname`
- transcript: docs/qemu-boot-test-v5.7.0.txt
