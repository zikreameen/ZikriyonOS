# ZikriyonOS 4.3.0 — launcher (app menu) + files window + GUI autostart

## Naya

- **Launcher** — Z emblem (rail ke top pe click) ya **F1** se apps menu: Terminal, zos,
  Files, System, Quit. Up/Down + Enter ya mouse click se choose. Esc band karta hai.
- **Files window** — 4th window "files — /etc": launcher se Files choose karo, `/etc` ki
  listing dikhti hai (zikrc, timezone, passwd, resolv.conf, os-release ...).
- **GUI autostart** — `gui on` likhne se `/etc/autogui` banta hai; agle boot pe zik-init
  khud `gui` chalata hai (desktop seedha khulta hai). `gui off` band karta hai.
  (Default off — smoke tests pe koi asar nahi.)
- Rail me 4 items (terminal, zos, files, system), focus cycle %4.

## Verify (QEMU -vga std 1280x800)

- `gui` -> sendkey f1 -> launcher (docs/zikd-launcher-v4.3.0.png)
- sendkey down down ret -> files window focused with /etc listing (docs/zikd-files-v4.3.0.png)
- sendkey esc -> back to shell
- transcript: docs/qemu-boot-test-v4.3.0.txt
