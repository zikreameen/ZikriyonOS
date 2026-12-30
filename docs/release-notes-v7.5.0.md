# ZikriyonOS 7.5.0 — Cosmic Edition phase 6: System Monitor

## Naya

- **System Monitor window** (launcher se "System" kholo, F1 -> "sys"):
  - live **RAM %** bar, **LOAD** (1-min load average) bar, **UPTIME** (h/m)
    — values `/proc/meminfo`, `/proc/loadavg`, `/proc/uptime` se, har redraw pe
  - kernel 7.3.11-ZIKOS, zik-sh (no_std, no_libc), ZikD + ZikWM (Noor)

## Phase 7 (aage)

- bottom dock + system tray, notification center, workspace overview
- Zikriyon Store

## Verify (QEMU)

- BIOS smoke 35/35, GUI smoke all passed
