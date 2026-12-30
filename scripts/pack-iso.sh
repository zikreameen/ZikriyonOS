#!/usr/bin/env bash
# ZikriyonOS — build a BIOS + UEFI bootable ISO from bzImage + initramfs.
# Usage: scripts/pack-iso.sh [VERSION]
#   VERSION defaults to 1.2.4  ->  build/ZikriyonOS-v1.2.4.iso
#
# Requirements: xorriso, grub-mkrescue, grub-mkstandalone,
#               grub-pc-bin (i386-pc modules) + grub-efi-amd64-bin (x86_64-efi modules).
#   Ubuntu/Debian: apt-get install grub-pc-bin grub-efi-amd64-bin grub-common xorriso mtools
# Set GRUB_DIR to the GRUB module root if it is not /usr/lib/grub.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
VERSION="${1:-6.0.3}"
KERNEL="$ROOT/build/linux/arch/x86/boot/bzImage"
INITRD="$ROOT/initramfs/initramfs.cpio.gz"
ISO="$ROOT/build/ZikriyonOS-v${VERSION}.iso"
STAGE="$ROOT/build/iso-root"
GRUB_DIR="${GRUB_DIR:-/usr/lib/grub}"

[ -f "$KERNEL" ] || { echo "missing $KERNEL — run scripts/build-kernel.sh" >&2; exit 1; }
[ -f "$INITRD" ] || { echo "missing $INITRD — run initramfs/build-initramfs.sh" >&2; exit 1; }

for t in xorriso grub-mkrescue grub-mkstandalone mformat mcopy mmd; do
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

# The UEFI loader is a grub-mkstandalone image whose root starts at (memdisk);
# find the ISO that holds /boot/bzImage and use it as the root device.
search --no-floppy --set=root --file /boot/bzImage

# UEFI GRUB otherwise fails with "error: no suitable video mode found." before
# handing over to the kernel: load the video modules and keep the text console.
insmod all_video
set gfxpayload=text

# Default: DRM graphics (i915 / amdgpu / simpledrm / bochs / vboxvideo / vmwgfx).
menuentry "ZikriyonOS ${VERSION} (ZIKOS kernel 7.3.11)" {
    linux /boot/bzImage console=ttyS0,115200 console=tty0 quiet
    initrd /boot/initramfs.cpio.gz
}

# console= order matters: the LAST console= is /dev/console (stdin/stdout of zik-init),
# so tty0 (the screen + keyboard) comes last and ttyS0 (serial log) first.
#
# Safe console: no DRM driver binds (nomodeset) -> plain VGA/EFI text console.
# Use this in VirtualBox if the default entry stops at
#   drm:vmwgfx unsupported hypervisor  /  drm:vbox_hw_init vbva_enable failed
#   reboot: System halted
menuentry "ZikriyonOS ${VERSION} (Safe Console / nomodeset)" {
    linux /boot/bzImage console=ttyS0,115200 console=tty0 nomodeset quiet
    initrd /boot/initramfs.cpio.gz
}

# VirtualBox (VMSVGA) / safe graphics: GRUB sets a 1280x800 framebuffer mode via VBE
# (BIOS) or GOP (UEFI); nomodeset keeps the DRM drivers off, so vesafb/efifb owns
# /dev/fb0 -> ZikD (gui) works in VirtualBox too.
menuentry "ZikriyonOS ${VERSION} (VirtualBox / safe graphics 1280x800)" {
    set gfxpayload=1280x800x32,1024x768x32,800x600x32
    linux /boot/bzImage console=ttyS0,115200 console=tty0 nomodeset quiet
    initrd /boot/initramfs.cpio.gz
}

# Desktop entry: kernel cmdline pe zikgui -> zik-init shell se pehle seedha ZikD desktop
# kholta hai (Windows jaisa boot-to-desktop). Framebuffer modes ka fallback list.
menuentry "ZikriyonOS ${VERSION} (Desktop — direct ZikD)" {
    set gfxpayload=1280x800x32,1024x768x32,800x600x32
    linux /boot/bzImage console=ttyS0,115200 console=tty0 nomodeset quiet zikgui
    initrd /boot/initramfs.cpio.gz
}

# VirtualBox ka VBE mode list har version me 1280x800 nahi rakhta — 1024x768 pakka
# hota hai. Agar upar wali entry se /dev/fb0 na mile to ye entry chuno.
menuentry "ZikriyonOS ${VERSION} (VirtualBox / safe graphics 1024x768)" {
    set gfxpayload=1024x768x32,800x600x32
    linux /boot/bzImage console=ttyS0,115200 console=tty0 nomodeset quiet
    initrd /boot/initramfs.cpio.gz
}

menuentry "ZikriyonOS ${VERSION} (verbose console)" {
    linux /boot/bzImage console=ttyS0,115200 console=tty0
    initrd /boot/initramfs.cpio.gz
}

menuentry "ZikriyonOS ${VERSION} (Safe Console / nomodeset, verbose)" {
    linux /boot/bzImage console=ttyS0,115200 console=tty0 nomodeset
    initrd /boot/initramfs.cpio.gz
}
EOF

# --- BIOS disk boot: boot.img (MBR code) + core.img (i386-pc GRUB core) ---
# `install DEVICE part` writes these into the MBR gap of the installed disk:
#   boot.img bytes 0..446 -> MBR boot code (partition table stays), kernel_sector=1
#   core.img             -> LBA 1.. (diskboot blocklist: start 2, len = core sectors)
# core.img prefix is (hd0,msdos1)/boot/grub -> the installer copies grub.cfg to
# /boot/grub/grub.cfg on the ESP.
mkdir -p "$STAGE/boot/grub/bios"
cp "$GRUB_DIR/i386-pc/boot.img" "$STAGE/boot/grub/bios/boot.img"
grub-mkimage -d "$GRUB_DIR/i386-pc" -O i386-pc \
  -p '(hd0,msdos1)/boot/grub' \
  -o "$STAGE/boot/grub/bios/core.img" \
  biosdisk part_msdos fat search search_fs_file configfile normal linux gzio \
  test echo ls help all_video vbe video_bochs video_cirrus minicmd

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
  # part_msdos/part_gpt: without them GRUB only sees (hd0) and cannot find a
  # partitioned ESP (installed disk) — the search for /boot/bzImage would fail.
  grub-mkstandalone -d "$GRUB_DIR/x86_64-efi" -O x86_64-efi \
    --modules="part_msdos part_gpt" \
    -o "$STAGE/EFI/BOOT/BOOTX64.EFI" \
    "boot/grub/grub.cfg=$STAGE/boot/grub/grub.cfg"
  # The El Torito EFI boot image must be a FAT filesystem image that holds
  # /EFI/BOOT/BOOTX64.EFI (OVMF / VirtualBox EFI load the file from that image —
  # a raw PE binary as the boot image fails with "BdsDxe: failed to load ... Not Found").
  EFI_IMG="$ROOT/build/efi.img"
  rm -f "$EFI_IMG"
  dd if=/dev/zero of="$EFI_IMG" bs=1M count=4 status=none
  mformat -i "$EFI_IMG" ::
  mmd -i "$EFI_IMG" ::/EFI ::/EFI/BOOT
  mcopy -i "$EFI_IMG" "$STAGE/EFI/BOOT/BOOTX64.EFI" ::/EFI/BOOT/BOOTX64.EFI
  chmod -R u+w "$FULL" 2>/dev/null || true
  rm -rf "$FULL"
  mkdir -p "$FULL"
  xorriso -osirrox on -indev "$BIOS_ISO" -extract / "$FULL" >/dev/null 2>&1
  chmod -R u+w "$FULL"
  mkdir -p "$FULL/EFI/BOOT"
  cp "$STAGE/EFI/BOOT/BOOTX64.EFI" "$FULL/EFI/BOOT/BOOTX64.EFI"
  cp "$EFI_IMG" "$FULL/efi.img"
  xorriso -as mkisofs -R -J -V ZIKRIYONOS \
    -b boot/grub/i386-pc/eltorito.img -no-emul-boot -boot-load-size 4 -boot-info-table \
    -eltorito-alt-boot -e efi.img -no-emul-boot \
    -isohybrid-gpt-basdat -o "$ISO" "$FULL" >/dev/null
  chmod -R u+w "$FULL" 2>/dev/null || true
  rm -rf "$FULL" "$BIOS_ISO" "$EFI_IMG"
fi

echo "==> ISO: $ISO"
ls -lh "$ISO"
echo "==> El Torito boot entries:"
xorriso -indev "$ISO" -report_el_torito plain 2>&1 | grep -E 'El Torito boot img' || true
