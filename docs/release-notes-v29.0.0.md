# ZikriyonOS 29.0.0 — Windows 11 feel batch 20: wallpaper cache (final perf)

## Naya

- **Wallpaper gradient cache**: draw_desktop pehle har redraw pe 800 rows ka gradient
  compute karta tha. Ab gradient ek baar `WALLBUF` (1280x800x4) me banta hai aur har
  redraw me memcpy se blit hota hai — wallpaper badalne pe hi recompute (WP change).
- Windows 11 feel series is batch ke saath complete: boot-to-desktop, dock+tray, launcher
  grid, snap (keyboard + drag), rounded corners, animations-lite (deferred 60fps tick),
  smooth cursor, Alt+Tab, QS, notifications, calendar, power, overview, store, Zinkyte
  (HTML view), installer wizard, files sidebar, lock screen clock, caches.

## Verify (QEMU)

- BIOS smoke 35/35, GUI smoke all passed
