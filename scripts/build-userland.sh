#!/usr/bin/env bash
# ZikriyonOS — build the Rust userland (zik-init + zik-sh), static, no BusyBox.
# Usage: scripts/build-userland.sh
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT/userland"

# The crate is #![no_std] with raw x86_64 syscalls: it links with -nostdlib,
# so no libc, no BusyBox and no dynamic loader are needed at all.
# If the musl target is installed (rustup target add x86_64-unknown-linux-musl)
# we build for it; otherwise the host gnu target produces the same static ELF.
TARGET="x86_64-unknown-linux-musl"
if rustc --print target-list | grep -qx "$TARGET" && \
   rustc --print sysroot | xargs -I{} test -d "{}/lib/rustlib/$TARGET/lib"; then
  echo "==> Building for $TARGET"
  cargo build --release --target "$TARGET"
  BIN="target/$TARGET/release/zik-init"
else
  echo "==> musl target not installed — building for host (still static, no libc)"
  cargo build --release
  BIN="target/release/zik-init"
fi

file "$BIN"
mkdir -p "$ROOT/initramfs"
cp "$BIN" "$ROOT/initramfs/init"
chmod +x "$ROOT/initramfs/init"
echo "==> Userland ready: $ROOT/initramfs/init"
