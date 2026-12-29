# ZikriyonOS 5.4.0 — ZikDM login screen

## Naya

- **ZikDM (login screen)** — `zikdm on` likhne se `/etc/zikdm` banta hai; uske baad `gui`
  (ya boot pe autostart) pehle ZikDM dikhata hai:
  - Noor gradient background + logo card
  - user (pehla user /etc/passwd se: `zikriyon`) aur password field (dots, amber cursor)
  - password `/etc/passwd` ke FNV-1a hash se check hota hai (passwd_check)
  - galat password -> "Incorrect password — try again"; Esc = cancel
  - sahi password -> `login_as(user)` (shell ka current user) -> ZikD desktop
- **`zikdm on|off`** builtin; `/etc/zikdm` persist/restore list me bhi add hua (6 files)
- ZikDM `KD_GRAPHICS` mode me chalta hai (fbcon text overdraw nahi), exit pe KD_TEXT.

## Verify (QEMU -vga std 1280x800)

- login screen: logo + user zikriyon + password dots (docs/zikdm-login-v5.4.0.png)
- password `zikos` + Enter -> desktop (docs/zikdm-desktop-v5.4.0.png)
- transcript: docs/qemu-boot-test-v5.4.0.txt
