#!/usr/bin/env bash
# ZikriyonOS — headless QEMU boot test.
# Usage: scripts/test-qemu.sh
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
KERNEL="$ROOT/build/linux/arch/x86/boot/bzImage"
INITRD="$ROOT/initramfs/initramfs.cpio.gz"
LOG="$ROOT/build/qemu-boot.log"

[ -f "$KERNEL" ] || { echo "missing $KERNEL — run scripts/build-kernel.sh" >&2; exit 1; }
[ -f "$INITRD" ] || { echo "missing $INITRD — run initramfs/build-initramfs.sh" >&2; exit 1; }

echo "==> Booting ZikriyonOS in QEMU (headless, serial console)"
timeout 60 qemu-system-x86_64 \
  -kernel "$KERNEL" \
  -initrd "$INITRD" \
  -append "console=ttyS0" \
  -nographic -m 512M -no-reboot 2>&1 | tee "$LOG" || true

echo
echo "==> Checking boot markers"
grep -q "ZikriyonOS" "$LOG" && echo "  [ok] ZikriyonOS banner" || echo "  [FAIL] banner"
grep -q "zikriyon@ZIKOS:" "$LOG" && echo "  [ok] zikriyon@ZIKOS:~$ prompt" || echo "  [FAIL] prompt"
grep -qi "kernel panic" "$LOG" && echo "  [FAIL] kernel panic" || echo "  [ok] no kernel panic"
