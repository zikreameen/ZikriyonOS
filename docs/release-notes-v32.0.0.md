# ZikriyonOS 32.0.0 — Aero Light: theme toggle + integer-DPI font boost

## Naya

- **Theme toggle via /etc/zikrc**:
  - default = **aero-light** (white windows, sky wallpaper, cobalt accent)
  - `theme dark` (ya `theme noor-dark`) likho -> **noor-dark** cosmic palette wapas
    (window bg, title bar, text, accent, wallpaper sab switch hote hain — `c_amber()` /
    `c_text()` / `wp_top()` helpers se)
- **Integer-DPI font boost**: `/etc/zikrc` me `fontscale 2` -> har `fb_text` 2x
  (`fb::FONT_BOOST`), labels bade aur saaf.
- (dirty-rect compositing next batch me.)

## Verify (QEMU)

- BIOS smoke 35/35, GUI smoke all passed
