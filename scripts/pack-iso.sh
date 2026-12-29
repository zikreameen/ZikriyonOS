#!/usr/bin/env bash
# ZikriyonOS — build a bootable ISO (BIOS + UEFI) from bzImage + initramfs.
# Usage: scripts/pack-iso.sh
# Requires: xorriso, mtools, grub-mkimage or grub-efi-amd64-bin (for UEFI).
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
KERNEL="$ROOT/build/linux/arch/x86/boot/bzImage"
INITRD="$ROOT/initramfs/initramfs.cpio.gz"
ISO="$ROOT/build/zikriyonos-1.0-x86_64.iso"
STAGE="$ROOT/build/iso-root"

[ -f "$KERNEL" ] || { echo "missing $KERNEL — run scripts/build-kernel.sh" >&2; exit 1; }
[ -f "$INITRD" ] || { echo "missing $INITRD — run initramfs/build-initramfs.sh" >&2; exit 1; }

rm -rf "$STAGE"
mkdir -p "$STAGE/boot/grub" "$STAGE/EFI/BOOT"

cp "$KERNEL" "$STAGE/boot/bzImage"
cp "$INITRD" "$STAGE/boot/initramfs.cpio.gz"

cat > "$STAGE/boot/grub/grub.cfg" <<'EOF'
set timeout=3
set default=0

menuentry "ZikriyonOS 1.0 (ZIKOS kernel)" {
    linux /boot/bzImage console=tty0 console=ttyS0,115200 quiet
    initrd /boot/initramfs.cpio.gz
}
EOF

# UEFI: standalone GRUB image (works when grub-efi-amd64-bin is installed)
if command -v grub-mkstandalone >/dev/null 2>&1; then
  grub-mkstandalone -O x86_64-efi \
    -o "$STAGE/EFI/BOOT/BOOTX64.EFI" \
    "boot/grub/grub.cfg=$STAGE/boot/grub/grub.cfg" || true
fi

# BIOS+UEFI ISO via xorriso
if command -v xorriso >/dev/null 2>&1; then
  xorriso -as mkisofs -R -J -V ZIKRIYONOS \
    -isohybrid-mbr /usr/lib/ISOLINUX/isohdpfx.bin \
    -b boot/grub/i386-pc/eltorito.img -no-emul-boot -boot-load-size 4 -boot-info-table \
    -eltorito-alt-boot -e EFI/BOOT/BOOTX64.EFI -no-emul-boot \
    -isohybrid-gpt-basdat -o "$ISO" "$STAGE" || \
  xorriso -as mkisofs -R -J -V ZIKRIYONOS -o "$ISO" "$STAGE"
  echo "==> ISO: $ISO"
else
  echo "xorriso not found — staging tree is at $STAGE"
  echo "You can copy bzImage + initramfs.cpio.gz straight onto a Ventoy USB instead."
fi
