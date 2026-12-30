# ZikriyonOS 8.1.0 — Cosmic Edition phase 11: system tray

## Naya

- **System tray** (dock ke right side me, clock ke pehle):
  - **NET** — green jab default route hai (/proc/net/route), warna grey
  - **VOL** — volume indicator (abhi static; audio stack nahi)
  - **BAT NN%** — battery level /sys/class/power_supply/BAT0/capacity se,
    laptop pe asli %, warna "BAT AC"

## Verify (QEMU)

- BIOS smoke 35/35, GUI smoke all passed
