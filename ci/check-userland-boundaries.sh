#!/usr/bin/env bash
set -euo pipefail

required=(
  core/sys core/fb shell/wm shell/zdm shell/zds shell/dock shell/launcher
  apps/terminal apps/files apps/zinkyte apps/settings apps/store
  themes/paper-glass packages/zikpkg initramfs kernel ci docs
)
for path in "${required[@]}"; do
  test -d "$path" || { echo "missing required feature directory: $path" >&2; exit 1; }
done

# Check only Rust source files. Empty app source trees are valid during this
# structural migration; when modules are added, framebuffer access is rejected.
mapfile -d '' app_sources < <(find apps -type f -name '*.rs' -print0)
if (("${#app_sources[@]}" > 0)); then
  if grep -nE '(/dev/fb[0-9]*|fb_(rect|text|ppm|write)|framebuffer::|core::fb)' "${app_sources[@]}"; then
    echo "application layer must not access framebuffer primitives directly" >&2
    exit 1
  fi
fi

echo "userland feature layout and framebuffer boundary: OK"
