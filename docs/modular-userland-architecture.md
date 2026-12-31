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


## Display output backend boundary

The userland now has a fixed-capacity `DisplayOutputBackend` contract. The live
`FbdevBackend` adapter describes the already-open `/dev/fb0` scanout and validates
geometry/stride before it is mirrored into ZDS. It explicitly reports that fbdev
currently has no modesetting, hotplug-event, multi-output, or hardware-cursor
capabilities in this implementation.

This is an architectural seam, not a claim that DRM/KMS is implemented. A future
DRM/KMS adapter can enumerate real connectors and independent scanout pipelines
behind the same contract. The current WM still opens and owns the fbdev mapping.
