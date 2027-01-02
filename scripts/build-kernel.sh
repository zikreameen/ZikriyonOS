#!/usr/bin/env bash
# ZikriyonOS — build the ZIKOS kernel from an immutable upstream source commit.
# Usage: scripts/build-kernel.sh [KERNEL_VERSION]
#   KERNEL_VERSION defaults to the pinned Linux 7.3.11 stable release.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
KVER="${1:-7.3.11}"
case "$KVER" in
  7.3.11) KERNEL_COMMIT="5e357b17c0c27529e0b1b9f1cf9abac3050b4d6f" ;;
  *)
    echo "ERROR: Linux $KVER has no reviewed ZikriyonOS source pin." >&2
    exit 2
    ;;
esac
WORK="$ROOT/build"
SRC="$WORK/linux"

mkdir -p "$WORK"

# 1. Fetch the exact upstream commit, never a moving linux-7.3.y branch.
if [ -d "$SRC" ] && ! grep -qx 'SUBLEVEL = 11' "$SRC/Makefile"; then
  echo "==> Removing cached kernel source that does not match Linux $KVER"
  rm -rf "$SRC"
fi
if [ ! -d "$SRC" ]; then
  echo "==> Downloading Linux $KVER at commit $KERNEL_COMMIT"
  curl -L --fail -o "$WORK/linux.tar.gz" \
    "https://codeload.github.com/gregkh/linux/tar.gz/$KERNEL_COMMIT"
  tar -xzf "$WORK/linux.tar.gz" -C "$WORK"
  mv "$WORK/linux-$KERNEL_COMMIT" "$SRC"
fi

# Verify the fetched tree's release identity before applying any local patch.
grep -qx 'VERSION = 7' "$SRC/Makefile"
grep -qx 'PATCHLEVEL = 3' "$SRC/Makefile"
grep -qx 'SUBLEVEL = 11' "$SRC/Makefile"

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
