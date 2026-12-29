# ZikriyonOS 4.0.0 — framebuffer graphics (GUI ka pehla layer)

## Naya

- **fb builtin** — /dev/fb0 (fbdev) par direct drawing, `mmap` se framebuffer:
  - `fb info` — 1280x800 bpp 32 stride 5120
  - `fb clear R G B`, `fb rect X Y W H R G B`
  - `fb text X Y TEXT` (8x8 font), `fb btext X Y TEXT` (2x)
  - `fb logo X Y [SCALE]` — ZikriyonOS logo (80x80 PPM, /usr/share/zikos/logo.ppm)
  - `fb gui` — desktop demo: dark background, logo, title, bottom panel
- **8x8 bitmap font** (DejaVuSans se generate, ASCII 32..126) — fb.rs me
- **mmap syscall** (sys.rs) — framebuffer mapping ke liye
- initramfs me /usr/share/zikos/logo.ppm

## Verify (v4.0.0 ISO)

- QEMU 1280x800 (std VGA): `fb info` -> 1280x800 bpp 32 stride 5120 (4096000 bytes)
- `fb gui` -> desktop drawn; screendump docs/fb-gui-v4.0.0-screenshot.png
- BIOS smoke 35/35, UEFI smoke all passed

## Agla

- evdev input (/dev/input/event*) — keyboard/mouse events
- window manager, terminal emulator, apps
