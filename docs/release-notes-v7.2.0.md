# ZikriyonOS 7.2.0 — Cosmic Edition phase 3: launcher app search

## Naya

- **Launcher me app search** (F1 / Z emblem):
  - launcher ke top pe search field — type karo (case-insensitive prefix match):
    `te` -> Terminal, `fi` -> Files, `se` -> Settings, `ca` -> Calc ...
  - matching rows hi dikhte hain; Up/Down sirf matches me ghoomta hai
  - Backspace = ek letter hatao, Esc = pehle search clear, phir launcher band
  - Enter ya row pe click = app kholo (filtered list ke hisaab se click mapping bhi fix)
  - kuch match na ho to "no match"

## Phase 4 (aage)

- bottom dock + system tray, quick settings panel, notification center
- workspace overview, Zikriyon Store, system monitor, about screen

## Verify (QEMU)

- BIOS smoke 35/35, GUI smoke all passed
