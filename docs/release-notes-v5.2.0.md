# ZikriyonOS 5.2.0 — settings toggles + wallpaper switch

## Naya

- **Settings window ab interactive** — 3 rows, Up/Down se select, Enter se toggle:
  1. `gui autostart: on/off` — /etc/autogui banata/hataata hai (agle boot pe desktop)
  2. `timezone: +05:30` — 5 values ka cycle (+05:30, +00:00, +03:00, +09:00, -05:00),
     /etc/timezone likhta hai (date local time usi se)
  3. `wallpaper: Noor/Qamar/Sahar` — desktop gradient palette badal jata hai
  (neeche read-only: hostname, version, display)
- **Wallpaper palettes** — Noor (indigo), Qamar (deep teal), Sahar (warm plum)
- Settings window me selection highlight + hint line "Enter: toggle  Up/Down: select"

## Verify (QEMU -vga std 1280x800)

- settings: rows + highlight (docs/zikd-settings-toggles-v5.2.0.png)
- Enter x3 -> autostart on, timezone +00:00, wallpaper Qamar (docs/zikd-wallpaper-qamar-v5.2.0.png)
- transcript: docs/qemu-boot-test-v5.2.0.txt
