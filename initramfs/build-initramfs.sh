#!/usr/bin/env bash
# ZikriyonOS — pack /init, /bin/zik-sh, /etc/os-release and the /dev nodes into initramfs.cpio.gz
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
mkdir -p "$STAGE"/{dev,proc,sys,tmp,etc,root,home,bin,mnt,var/log,usr/bin,var/lib/zos,zos,usr/share/zikos}
# Ship a small welcome document so the first-run Files app has real content to browse.
mkdir -p "$STAGE/home/Documents"
cat > "$STAGE/home/Documents/Welcome.txt" <<'EOF'
Welcome to ZikriyonOS.

This is your home folder. Use Zikriyon Files to browse folders and preview text files.
EOF
chmod 644 "$STAGE/home/Documents/Welcome.txt"
# Deterministically synthesize and embed the built-in Paper Glass PCM system cues.
SOUND_OUT="$ROOT/build/paper-glass-sounds"
python3 "$ROOT/assets/sounds/paper-glass/generate.py" --output-dir "$SOUND_OUT"
mkdir -p "$STAGE/usr/share/sounds/paper-glass"
cp "$SOUND_OUT"/*.wav "$STAGE/usr/share/sounds/paper-glass/"
cp "$SOUND_OUT/manifest.json" "$STAGE/usr/share/sounds/paper-glass/manifest.json"
chmod 644 "$STAGE"/usr/share/sounds/paper-glass/*
cp "$ROOT/initramfs/init" "$STAGE/init"
chmod 755 "$STAGE/init"
cp "$ROOT/initramfs/usr/bin/zds-probe" "$STAGE/usr/bin/zds-probe"
chmod 755 "$STAGE/usr/bin/zds-probe"
cp "$ROOT/initramfs/usr/bin/zik-inputd" "$STAGE/usr/bin/zik-inputd"
chmod 755 "$STAGE/usr/bin/zik-inputd"
cp "$ROOT/initramfs/usr/bin/zik-files" "$STAGE/usr/bin/zik-files"
chmod 755 "$STAGE/usr/bin/zik-files"
cp "$ROOT/initramfs/usr/bin/zik-settings" "$STAGE/usr/bin/zik-settings"
chmod 755 "$STAGE/usr/bin/zik-settings"
# zik-sh is compiled into the same static binary as zik-init; ship it as /bin/zik-sh too.
cp "$ROOT/initramfs/init" "$STAGE/bin/zik-sh"
chmod 755 "$STAGE/bin/zik-sh"
cp "$ROOT/initramfs/os-release" "$STAGE/etc/os-release"
chmod 644 "$STAGE/etc/os-release"
# Build identity is embedded in the image, never read from a previously published ISO.
VERSION="${ZIKOS_VERSION:-32.0.0}"
GIT_SHA="${ZIKOS_GIT_SHA:-$(git -C "$ROOT" rev-parse HEAD)}"
TARGET="${ZIKOS_TARGET:-x86_64-unknown-linux-gnu}"
cat > "$STAGE/etc/zikos-release" <<EOF
NAME="ZikriyonOS"
ID=zikriyonos
VERSION="$VERSION"
GIT_SHA="$GIT_SHA"
TARGET="$TARGET"
EOF
chmod 644 "$STAGE/etc/zikos-release"
# rc hook: zik-init runs these builtins before the interactive shell starts
cp "$ROOT/initramfs/zikrc" "$STAGE/etc/zikrc"
chmod 644 "$STAGE/etc/zikrc"
# DNS server for nslookup (QEMU user-net / VirtualBox NAT: 10.0.2.3)
cp "$ROOT/initramfs/resolv.conf" "$STAGE/etc/resolv.conf"
chmod 644 "$STAGE/etc/resolv.conf"
# users for login / su / passwd
cp "$ROOT/initramfs/passwd" "$STAGE/etc/passwd"
chmod 644 "$STAGE/etc/passwd"
# UTC offset for date (default IST +05:30)
cp "$ROOT/initramfs/timezone" "$STAGE/etc/timezone"
chmod 644 "$STAGE/etc/timezone"
# zos package repository (packages: hello, sysinfo, motd, zikcalc)
cp -r "$ROOT/initramfs/zos/repo" "$STAGE/zos/repo"
# ZikriyonOS logo for fb logo / fb gui (80x80 P3 PPM)
cp "$ROOT/initramfs/share/zikos/logo.ppm" "$STAGE/usr/share/zikos/logo.ppm"
chmod 644 "$STAGE/usr/share/zikos/logo.ppm"

# Write ONE cpio newc archive: every file in the staging tree plus the two device
# nodes /dev/console (char 5:1) and /dev/null (char 1:3). mknod needs root, so the
# device nodes are emitted as cpio records directly (no root needed, no concatenated
# archives — the kernel rejects "junk" after a second archive).
python3 - "$STAGE" "$OUT" <<'PY'
import gzip
import os
import stat
import sys

stage, out = sys.argv[1], sys.argv[2]


def newc(name, mode, data=b"", ino=0, rdevmajor=0, rdevminor=0, mtime=0):
    nameb = name.encode() + b"\0"
    nlink = 2 if stat.S_ISDIR(mode) else 1
    fields = [ino, mode, 0, 0, nlink, mtime, len(data), 0, 0, rdevmajor, rdevminor, len(nameb), 0]
    hdr = b"070701" + b"".join(b"%08X" % f for f in fields)
    pad = b"\0" * ((4 - (len(hdr) + len(nameb)) % 4) % 4)
    body = data + b"\0" * ((4 - len(data) % 4) % 4)
    return hdr + nameb + pad + body


entries = []
ino = 1
for dirpath, dirnames, filenames in os.walk(stage):
    dirnames.sort()
    filenames.sort()
    rel = os.path.relpath(dirpath, stage)
    for d in dirnames:
        p = os.path.join(dirpath, d)
        name = d if rel == "." else rel + "/" + d
        entries.append(newc(name, stat.S_IFDIR | 0o755, ino=ino))
        ino += 1
    for f in filenames:
        p = os.path.join(dirpath, f)
        name = f if rel == "." else rel + "/" + f
        st = os.stat(p)
        mode = stat.S_IFREG | stat.S_IMODE(st.st_mode)
        with open(p, "rb") as fh:
            data = fh.read()
        entries.append(newc(name, mode, data=data, ino=ino, mtime=int(st.st_mtime)))
        ino += 1

# device nodes
entries.append(newc("dev/console", stat.S_IFCHR | 0o600, ino=ino, rdevmajor=5, rdevminor=1))
ino += 1
entries.append(newc("dev/null", stat.S_IFCHR | 0o666, ino=ino, rdevmajor=1, rdevminor=3))

# trailer
trailer = newc("TRAILER!!!", 0)
archive = b"".join(entries) + trailer
archive += b"\0" * ((512 - len(archive) % 512) % 512)

with gzip.open(out, "wb", compresslevel=9) as gz:
    gz.write(archive)

print("initramfs: %d entries, %d bytes compressed" % (len(entries), os.path.getsize(out)))
PY

echo "==> initramfs: $OUT"
ls -lh "$OUT"
