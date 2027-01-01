#!/usr/bin/env bash
# ZikriyonOS — build the ZIKOS kernel (Linux LTS + ZIKOS branding).
# Usage: scripts/build-kernel.sh [KERNEL_VERSION]
#   KERNEL_VERSION defaults to 7.3.11 (the Linux LTS branch used by ZikriyonOS).
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
KVER="${1:-7.3.11}"
BRANCH="linux-${KVER%.*}.y"
WORK="$ROOT/build"
SRC="$WORK/linux"

mkdir -p "$WORK"

# 1. Fetch the Linux LTS source (single tarball).
if [ ! -d "$SRC" ]; then
  echo "==> Downloading Linux $KVER ($BRANCH)"
  curl -L --fail -o "$WORK/linux.tar.gz" \
    "https://codeload.github.com/gregkh/linux/tar.gz/refs/heads/$BRANCH"
  tar -xzf "$WORK/linux.tar.gz" -C "$WORK"
  mv "$WORK/linux-$BRANCH" "$SRC"
fi

# 2. Apply the ZIKOS branding patch (boot logo swap) — safe, source files untouched.
cd "$SRC"
for p in "$ROOT"/kernel/patches/*.patch; do
  [ -e "$p" ] || continue
  echo "==> Checking $(basename "$p")"
  if patch -p1 --dry-run --forward < "$p" >/dev/null 2>&1; then
    patch -p1 --forward < "$p"
  elif patch -p1 --dry-run --reverse < "$p" >/dev/null 2>&1; then
    echo "==> Already applied: $(basename "$p")"
  else
    echo "ERROR: branding patch neither applies cleanly nor appears already applied: $p" >&2
    exit 1
  fi
done

# 3. Configure with the ZIKOS defconfig.
cp "$ROOT/kernel/zikos_defconfig" "$SRC/.config"
make ARCH=x86_64 olddefconfig

# 4. Build bzImage (single core builds fine, use nproc for speed).
make ARCH=x86_64 -j"$(nproc)" bzImage

echo "==> Kernel built: $SRC/arch/x86/boot/bzImage"
ls -lh "$SRC/arch/x86/boot/bzImage"
