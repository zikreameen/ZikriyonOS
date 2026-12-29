#!/usr/bin/env bash
# Run the QEMU smoke tests against a built ISO.
# usage: tests/run.sh [ZikriyonOS.iso]   (default: newest build/ZikriyonOS-*.iso)
set -euo pipefail
cd "$(dirname "$0")/.."
ISO="${1:-$(ls -t build/ZikriyonOS-*.iso 2>/dev/null | head -1)}"
if [ -z "${ISO:-}" ]; then
  echo "tests/run.sh: no ISO — build one with scripts/pack-iso.sh, or pass the path"
  exit 2
fi
echo "testing: $ISO"
exec python3 tests/smoke.py "$ISO"
