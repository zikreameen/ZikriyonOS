#!/usr/bin/env bash
set -euo pipefail
required=(core/sys core/fb shell/wm shell/dock shell/launcher apps/terminal apps/files apps/zinkyte apps/settings apps/store themes/paper-glass packages/zikpkg initramfs kernel ci docs)
for path in "${required[@]}"; do
  test -d "$path" || { echo "missing required feature directory: $path" >&2; exit 1; }
done
if find apps -type f -name '*.rs' -print0 | xargs -0 -r grep -nE '(/dev/fb[0-9]*|fb_(rect|text|ppm|write)|framebuffer::|core::fb)' ; then
  echo "application layer must not access framebuffer primitives directly" >&2
  exit 1
fi
echo "userland feature layout and framebuffer boundary: OK"
