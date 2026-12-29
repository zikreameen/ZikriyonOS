# ZikriyonOS 5.0.0 — Desktop Edition

ZikriyonOS 5.0.0 = **Desktop Edition**: apna display server (ZikD), apna window manager
(ZikWM, Noor design), apna launcher, files, settings, terminal. Kernel ke alawa sab kuch
apna — koi X11/Wayland/KDE/GTK nahi.

## 5.0.0 me naya

- **Settings window** — launcher me 6th item "Settings": hostname, timezone, gui autostart,
  version, display (ZikD / ZikWM (Noor)) — live system se padha jata hai.
- **Launcher 6 items** — Terminal, zos, Files, System, Settings, Quit (F1 ya Z emblem).
- **Rail 5 items**, focus cycle 5 windows.

## Desktop Edition me kya hai (v4.0 -> v5.0)

| Cheez | Kya |
|---|---|
| ZikD display server | /dev/fb0 par draw, evdev keyboard + mouse, KD_GRAPHICS console mode |
| ZikWM (Noor) | angular windows (cut corner), amber accent, left rail, clock+date pill, logo |
| Windows | terminal (zik-sh commands), zos, system, files (/etc + `..` + file viewer), settings |
| Input | Tab focus, arrows move, F1 launcher, F4 close, mouse drag, close/minimise buttons |
| Apps | launcher, files window, terminal window, settings |
| Autostart | `gui on` + `persist` -> boot pe desktop seedha khulta hai |
| Right-click | desktop context menu (Terminal, Files, Close menu) |

## Verify (QEMU -vga std 1280x800)

- launcher 6 items (docs/zikd-launcher-v5.0.0.png)
- settings window: hostname ZIKOS, timezone +05:30, gui autostart off, version 5.0.0
  (docs/zikd-settings-v5.0.0.png)
- transcript: docs/qemu-boot-test-v5.0.0.txt
