# ZikriyonOS 31.0.0 — Aero Light polish: glass title bar + taskbar window pills

## Naya

- **Aero glass title bar**: 1px white specular highlight at the top of the title bar +
  1px bottom inner bevel (#CBD5E1) — Windows 7 Aero 3D depth on the light theme.
  Focused window: 2px cobalt top line.
- **Taskbar active window pills**: open windows ab taskbar me pills ke roop me dikhte hain
  (title ka first 8 ASCII chars), focused window pe cobalt underline + light-blue fill.
- Fix: pill title truncation byte-safe (multi-byte em dash se panic hota tha).

## Verify (QEMU)

- BIOS smoke 35/35, GUI smoke all passed
