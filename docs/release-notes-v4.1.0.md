# ZikriyonOS 4.1.0 — ZikD display server + ZikWM (Noor design)

Sab kuch apna: framebuffer (/dev/fb0), evdev input (/dev/input/event*), compositor,
window frames, panel. Koi X11, Wayland, KDE Plasma, GTK nahi.

## Naya

- **ZikD display server** (`gui` builtin) — /dev/fb0 par draw, evdev keyboard padhta hai
  (device name me "keyboard" dhoondhta hai, /sys/class/input/eventN/device/name)
- **ZikWM window manager** — 3 windows, focus cycle, move
- **Noor design language** (unique, Windows 11 jaisa nahi):
  - deep indigo vertical gradient canvas, amber (sona) accents
  - **angular windows** — top-right corner cut (diagonal), amber title tab + focus border
  - **left vertical rail** with the Z emblem and 3 items (active = amber bar)
  - **floating top pill** with the clock (IST)
  - ZikriyonOS logo watermark right side
  - bottom status line
- **Keys**: Tab = next window (focus), arrows = move the focused window, q / Esc = quit

## Verify (QEMU, -vga std 1280x800)

- `gui` -> ZikD start; screendump: focus 1 = zik-sh (amber border) -> sendkey tab ->
  focus 2 = zos -> sendkey down down -> window moved -> sendkey esc -> back to shell
- screenshots: docs/zikd-noor-v4.1.0-focus1.png, docs/zikd-noor-v4.1.0-focus2.png
- transcript: docs/qemu-boot-test-v4.1.0.txt
