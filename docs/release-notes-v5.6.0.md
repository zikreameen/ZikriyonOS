# ZikriyonOS 5.6.0 — stability: GUI smoke test in CI

## Naya

- **`tests/gui_smoke.py`** — GUI ka automated test: ISO ko `-vga std` + monitor socket ke
  saath boot karta hai, `gui` chalata hai, QEMU monitor se `screendump` leta hai (P6 PPM
  khud parse karta hai, koi PIL nahi), aur check karta hai:
  1. desktop draw hua (1280x800, lit ratio > 2%)
  2. `sendkey f1` pe screen badli (launcher khula)
  Phir Esc/Tab/Esc se desktop band karke poweroff.
- **CI qemu-smoke job me naya step** — "Run the GUI smoke test" (BIOS + UEFI + GUI smoke,
  teeno latest release ISO pe).
- Local run: `python3 tests/gui_smoke.py build/ZikriyonOS-v5.6.0.iso`
  -> `PASS desktop drawn (1280x800, 96.0% lit, mean 21.6)`, `PASS F1 opens the launcher`.

## Abhi bhi baki (v6.0.0 se pehle)

- partition table + BIOS disk boot (installer abhi FAT16 superfloppy, UEFI-only)
- real hardware test (HP EliteBook, VirtualBox)
- GUI screenshot regression tests har app ke liye (abhi desktop + launcher)

## Verify (v5.6.0 ISO)

- gui_smoke: all passed
- BIOS smoke: 35/35
- transcript: docs/qemu-boot-test-v5.6.0.txt
