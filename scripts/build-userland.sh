#!/usr/bin/env bash
# ZikriyonOS — build the Rust userland (zik-init + zik-sh), static, no BusyBox.
# Usage: scripts/build-userland.sh
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT/userland"

# The crate is #![no_std] with raw x86_64 syscalls and links with
# -nostdlib -nostartfiles -static: the host target triple is used, but the
# output has no libc, no crt objects, no dynamic loader and no BusyBox.
# (Do not build for x86_64-unknown-linux-musl: rustc force-links that target's
#  self-contained crt1.o, which also defines _start and breaks the link.)
cargo build --release
BIN="target/release/zik-init"

file "$BIN"
mkdir -p "$ROOT/initramfs"
cp "$BIN" "$ROOT/initramfs/init"
chmod +x "$ROOT/initramfs/init"
mkdir -p "$ROOT/initramfs/usr/bin"
cp "$ROOT/userland/target/release/zds-probe" "$ROOT/initramfs/usr/bin/zds-probe"
chmod +x "$ROOT/initramfs/usr/bin/zds-probe"
cp "$ROOT/userland/target/release/zik-inputd" "$ROOT/initramfs/usr/bin/zik-inputd"
chmod +x "$ROOT/initramfs/usr/bin/zik-inputd"
cp "$ROOT/userland/target/release/zik-files" "$ROOT/initramfs/usr/bin/zik-files"
chmod +x "$ROOT/initramfs/usr/bin/zik-files"
cp "$ROOT/userland/target/release/zik-settings" "$ROOT/initramfs/usr/bin/zik-settings"
chmod +x "$ROOT/initramfs/usr/bin/zik-settings"
echo "==> Userland ready: $ROOT/initramfs/init"
echo "==> ZDS probe ready: $ROOT/initramfs/usr/bin/zds-probe"
