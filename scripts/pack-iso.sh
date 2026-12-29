#!/usr/bin/env bash
# ZikriyonOS — build a BIOS + UEFI bootable ISO from bzImage + initramfs.
# Usage: scripts/pack-iso.sh [VERSION]
#   VERSION defaults to 1.2.1  ->  build/ZikriyonOS-v1.2.1.iso
#
# Requirements: xorriso, grub-mkrescue, grub-mkstandalone,
#               grub-pc-bin (i386-pc modules) + grub-efi-amd64-bin (x86_64-efi modules).
#   Ubuntu/Debian: apt-get install grub-pc-bin grub-efi-amd64-bin grub-common xorriso mtools
# Set GRUB_DIR to the GRUB module root if it is not /usr/lib/grub.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
VERSION="${1:-1.2.1}"
KERNEL="$ROOT/build/linux/arch/x86/boot/bzImage"
INITRD="$ROOT/initramfs/initramfs.cpio.gz"
ISO="$ROOT/build/ZikriyonOS-v${VERSION}.iso"
STAGE="$ROOT/build/iso-root"
GRUB_DIR="${GRUB_DIR:-/usr/lib/grub}"

[ -f "$KERNEL" ] || { echo "missing $KERNEL — run scripts/build-kernel.sh" >&2; exit 1; }
[ -f "$INITRD" ] || { echo "missing $INITRD — run initramfs/build-initramfs.sh" >&2; exit 1; }

for t in xorriso grub-mkrescue grub-mkstandalone; do
  if ! command -v "$t" >/dev/null 2>&1; then
    echo "missing $t — install grub-pc-bin grub-efi-amd64-bin grub-common xorriso mtools" >&2
    echo "or copy bzImage + initramfs.cpio.gz straight onto a Ventoy USB." >&2
    exit 0
  fi
done

rm -rf "$STAGE"
mkdir -p "$STAGE/boot/grub" "$STAGE/EFI/BOOT"

cp "$KERNEL" "$STAGE/boot/bzImage"
cp "$INITRD" "$STAGE/boot/initramfs.cpio.gz"

cat > "$STAGE/boot/grub/grub.cfg" <<EOF
set timeout=10
set default=0

# Default: DRM graphics (i915 / amdgpu / simpledrm / bochs / vboxvideo / vmwgfx).
menuentry "ZikriyonOS ${VERSION} (ZIKOS kernel 7.3.11)" {
    linux /boot/bzImage console=tty0 console=ttyS0,115200 quiet
    initrd /boot/initramfs.cpio.gz
}

# Safe console: no DRM driver binds (nomodeset) -> plain VGA/EFI text console.
# Use this in VirtualBox if the default entry stops at
#   drm:vmwgfx unsupported hypervisor  /  drm:vbox_hw_init vbva_enable failed
#   reboot: System halted
menuentry "ZikriyonOS ${VERSION} (Safe Console / nomodeset)" {
    linux /boot/bzImage console=tty0 console=ttyS0,115200 nomodeset quiet
    initrd /boot/initramfs.cpio.gz
}

menuentry "ZikriyonOS ${VERSION} (verbose console)" {
    linux /boot/bzImage console=tty0 console=ttyS0,115200
    initrd /boot/initramfs.cpio.gz
}

menuentry "ZikriyonOS ${VERSION} (Safe Console / nomodeset, verbose)" {
    linux /boot/bzImage console=tty0 console=ttyS0,115200 nomodeset
    initrd /boot/initramfs.cpio.gz
}
EOF

# Path A: grub-mkrescue with the system GRUB module root builds BIOS + UEFI in one step.
# (grub-mkrescue can exit 0 even when it failed to find its modules, so verify the
#  El Torito boot entries really exist before accepting its output.)
if grub-mkrescue -o "$ISO" "$STAGE" -- -volid ZIKRIYONOS >/dev/null 2>&1 \
   && xorriso -indev "$ISO" -report_el_torito plain 2>/dev/null | grep -q 'El Torito boot img'; then
  echo "==> grub-mkrescue (BIOS + UEFI)"
else
  rm -f "$ISO"
  # Path B: grub-mkrescue with a single platform dir (BIOS), then add the UEFI loader.
  echo "==> grub-mkrescue single-platform fallback (BIOS + manual UEFI)"
  BIOS_ISO="$ROOT/build/bios-only.iso"
  FULL="$ROOT/build/iso-full"
  grub-mkrescue -d "$GRUB_DIR/i386-pc" -o "$BIOS_ISO" "$STAGE" -- -volid ZIKRIYONOS
  grub-mkstandalone -d "$GRUB_DIR/x86_64-efi" -O x86_64-efi \
    -o "$STAGE/EFI/BOOT/BOOTX64.EFI" \
    "boot/grub/grub.cfg=$STAGE/boot/grub/grub.cfg"
  chmod -R u+w "$FULL" 2>/dev/null || true
  rm -rf "$FULL"
  mkdir -p "$FULL"
  xorriso -osirrox on -indev "$BIOS_ISO" -extract / "$FULL" >/dev/null 2>&1
  chmod -R u+w "$FULL"
  mkdir -p "$FULL/EFI/BOOT"
  cp "$STAGE/EFI/BOOT/BOOTX64.EFI" "$FULL/EFI/BOOT/BOOTX64.EFI"
  xorriso -as mkisofs -R -J -V ZIKRIYONOS \
    -b boot/grub/i386-pc/eltorito.img -no-emul-boot -boot-load-size 4 -boot-info-table \
    -eltorito-alt-boot -e EFI/BOOT/BOOTX64.EFI -no-emul-boot \
    -isohybrid-gpt-basdat -o "$ISO" "$FULL" >/dev/null
  chmod -R u+w "$FULL" 2>/dev/null || true
  rm -rf "$FULL" "$BIOS_ISO"
fi

echo "==> ISO: $ISO"
ls -lh "$ISO"
echo "==> El Torito boot entries:"
xorriso -indev "$ISO" -report_el_torito plain 2>&1 | grep -E 'El Torito boot img' || true
