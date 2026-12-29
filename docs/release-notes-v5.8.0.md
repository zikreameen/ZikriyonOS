# ZikriyonOS 5.8.0 — Desktop Edition release candidate

Ye v6.0.0 (pehla stable GUI desktop OS release) se pehle ka RC hai: koi bada naya feature
nahi — docs + hardware checklist final, aur saare tests green.

## 5.x series me kya bana (Desktop Edition)

| Version | Feature |
|---|---|
| v4.0.0 | `fb` framebuffer graphics (/dev/fb0, mmap, 8x8 font, logo, `fb gui`) |
| v4.1.0 | ZikD display server + ZikWM (Noor design), evdev keyboard, `gui` |
| v4.2.0 | terminal window (zik-sh commands), evdev mouse + drag, KD_GRAPHICS |
| v4.3.0 | launcher (F1 / Z emblem), files window, `gui on|off` autostart |
| v4.4.0 | window close/minimise buttons, F4 close, files navigation |
| v4.5.0 | files `..` + file viewer, desktop right-click menu |
| v4.6.0 | boot pe desktop (`gui on` + `persist`), clock pill me date |
| v5.0.0 | Desktop Edition: settings window, launcher 6 items, rail 5 |
| v5.1.0 | window management: maximise (F5), z-order, resize, double buffer |
| v5.2.0 | settings toggles: gui autostart, timezone, wallpaper (Noor/Qamar/Sahar) |
| v5.3.0 | naye apps: notes (editor, F2 save) + calc (expression evaluator) |
| v5.4.0 | ZikDM login screen (`zikdm on`), password via /etc/passwd hash |
| v5.5.0 | `setup` first-boot wizard |
| v5.6.0 | GUI smoke test in CI (`tests/gui_smoke.py`) |
| v5.7.0 | partition-table installer (`install DEVICE part`: MBR + ESP) + GRUB part_msdos |
| v5.8.0 | release candidate: hardware checklist (GUI, ZikDM, setup, install part) |

## Hardware checklist (docs/hardware-test-checklist.md)

13 sections: ISO boot (BIOS/UEFI), basic commands, disk test, persistence, network,
keyboard, shutdown, GUI (ZikD/ZikWM), ZikDM, setup, desktop at boot, install part.

## Tests (v5.8.0 ISO)

- BIOS smoke: 35/35
- UEFI smoke: all passed
- GUI smoke: desktop drawn + F1 launcher
- ziktest: 31 checks
- CI: userland, scripts, config, qemu-smoke (BIOS + UEFI + GUI)

## v6.0.0 ke liye baki

- real hardware test (HP EliteBook, VirtualBox — checklist ke saath)
- BIOS disk boot (MBR boot code + grub i386-pc stage) — abhi disk se boot UEFI-only
