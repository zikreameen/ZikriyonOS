# ZikriyonOS 9.0.0 — direct GUI boot (no choosing) + Zinkyte GUI

## Naya

- **Boot -> seedha desktop** (Windows jaisa): GRUB ka **default entry ab "Desktop — direct
  ZikD"** hai (timeout 2 s, koi choose nahi karna) — zikgui cmdline flag se zik-init
  shell se pehle ZikD desktop kholta hai.
  Console entries neeche list me hain (debug/safe mode ke liye).
- **GUI se bahar (console 'q')**: desktop band karne ke liye console/serial pe `q` ya
  Ctrl+C — shell prompt wapas (isliye smoke tests bhi desktop-first boot pe pass hote hain).
- **Zinkyte GUI panel (F7)** — browser ab GUI me:
  - upar address/search input field + current engine
  - type karo + **Enter** -> search ya https:// URL open (`zinkyte ...` chal ke output dikhta hai)
  - Esc = band, Backspace = delete
  - engines wahi: Zinkyte (default), Google, Bing, DuckDuckGo, Brevo
- tests: smoke.py + gui_smoke.py desktop-first boot handle karte hain (prompt na aaye to
  'q' bhejte hain).

## Verify (QEMU)

- default boot (koi key nahi) -> desktop  [docs/zikd-default-boot-v9.0.0.png]
- F7 -> Zinkyte panel                       [docs/zinkyte-panel-v9.0.0.png]
- BIOS smoke 35/35, GUI smoke all passed
