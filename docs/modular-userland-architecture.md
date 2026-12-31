# Modular userland layout

This branch establishes stable ownership boundaries while preserving the existing
static PID 1 executable and runtime behavior.

- core/sys: raw Linux syscall interface.
- core/fb: framebuffer primitives and bitmap font.
- shell/wm: current window manager and desktop event loop.
- shell/dock, shell/launcher: extraction boundaries; implementation remains in
  the existing WM until behavior-preserving module extraction is tested.
- apps/*: app-owned behavior; no direct framebuffer access.
- themes/paper-glass: centralized visual tokens.
- packages/zikpkg: package manager boundary.
- initramfs, kernel, ci, docs: existing system/build assets.

The executable remains no_std + no_main, uses direct syscalls, and is validated as a
static ELF by CI. Initramfs generation continues to write /etc/zikos-release;
ISO CI continues to emit and verify SHA256SUMS.
