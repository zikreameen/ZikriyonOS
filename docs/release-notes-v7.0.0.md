# ZikriyonOS 7.0.0 — Cosmic Edition theme (phase 1)

Design identity: **Cosmic Dark** — midnight navy, violet, electric blue; minimal,
translucent panels; the ZikriyonOS emblem.

## Naya

- **Cosmic palette**: violet accent (139,108,255), electric blue (72,148,255),
  midnight navy panels (20,18,44) + title bars (34,26,74), 3 wallpapers recolored
  (Noor / Qamar / Sahar).
- **Desktop widgets (right side)**:
  - clock + date card ("09:08", "30 Dec", ZikriyonOS)
  - system card: RAM %, LOAD (1 min load average ×10 bar), UPTIME (h/m) — /proc/meminfo,
    /proc/loadavg, /proc/uptime
- Windows, launcher, settings, terminal, files — sab naye cosmic colors me.

## Phase 2 (next)

- bottom dock + system tray (wifi/sound/battery/clock)
- quick settings panel, power menu, notification center
- app search (launcher me search field), workspaces overview
- Zikriyon Store, system monitor, about screen

## Verify (QEMU)

- Desktop entry -> cosmic desktop + widgets (docs/zikd-cosmic-v7.0.0.png)
- BIOS smoke 35/35, GUI smoke all passed
