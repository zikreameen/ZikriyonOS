#!/usr/bin/env bash
# ZikriyonOS — pack /init + /etc/os-release into initramfs.cpio.gz
# Usage: initramfs/build-initramfs.sh
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
STAGE="$ROOT/build/initramfs-root"
OUT="$ROOT/initramfs/initramfs.cpio.gz"

if [ ! -x "$ROOT/initramfs/init" ]; then
  echo "initramfs/init missing — run scripts/build-userland.sh first" >&2
  exit 1
fi

rm -rf "$STAGE"
mkdir -p "$STAGE"/{dev,proc,sys,tmp,etc,root,bin}
cp "$ROOT/initramfs/init" "$STAGE/init"
chmod 755 "$STAGE/init"
cp "$ROOT/initramfs/os-release" "$STAGE/etc/os-release"
chmod 644 "$STAGE/etc/os-release"

cd "$STAGE"
find . -print0 | cpio --null -o -H newc 2>/dev/null | gzip -9 > "$OUT"

echo "==> initramfs: $OUT"
ls -lh "$OUT"
