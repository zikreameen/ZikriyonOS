# ZikriyonOS 6.0.5 — touchscreen support (touch laptops)

## Naya

- **Touchscreen / absolute pointer support** in ZikD:
  - `touch_open()` — input device jiska naam `touch` / `tablet` ho (Touchscreen, QEMU USB Tablet ...)
  - `EV_ABS` (ABS_X / ABS_Y) ko `EVIOCGABS` se padhe gaye min/max se screen (FB_W/FB_H) pe scale karta hai
  - `BTN_TOUCH` press -> left click (window focus, launcher item, drag title, resize corner),
    release -> drag/resize end — wahi code path jo mouse ka hai
  - poll ab 3 fds: keyboard, mouse, touchscreen (jo available hon)
- Touch laptop pe: ungli se window drag, launcher item tap, title bar ke buttons tap, settings rows tap.

## Verify (QEMU, `-usb -device usb-tablet`)

- gui -> screendump -> monitor `mouse_move 300 150` (absolute pointer) -> screendump:
  screen changed (cursor/pointer moved) -> absolute/touch path active.
- BIOS smoke 35/35 (v6.0.5 ISO)
