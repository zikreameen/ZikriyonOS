# ZikriyonOS 10.0.0 — Windows 11 feel, batch 1: smooth cursor + 60 fps tick + task switcher

## Cursor (Windows 11 jaisa smooth)

- **16 ms tick (60 fps)**: poll timeout 400 ms -> 16 ms; input events drain hote hain,
  phir ek hi deferred draw (`DRAW_PENDING` -> `draw_now()`).
- **Subpixel accumulator**: pehle `value*3/4` truncate hota tha -> dheere move me delta 0
  -> cursor "atak" jata tha. Ab 1/4 px fractions `FRAC_X` / `FRAC_Y` me accumulate hote
  hain (0.25+0.25+0.25+0.25 = 1 px) -> har chhota move bhi count hota hai.
- per-event clamp 40 px wahi.

## Task switcher

- **Alt+Tab** -> workspace/task switcher (wahi overview panel: window list, focused/closed
  tag, Up/Down + Enter se focus, Esc band). Alt release track hota hai (key release events).

## Verify (QEMU)

- BIOS smoke 35/35, GUI smoke all passed

## Baaki (batch 2)

- centered taskbar + app icons, start menu grid, snap layouts, rounded corners + shadow,
  animations, desktop icons, quick settings flyout with sliders, calendar, settings
  sections, file manager GUI, Zinkyte HTML view, installer wizard GUI, lock screen
