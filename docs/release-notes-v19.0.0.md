# ZikriyonOS 19.0.0 — Windows 11 feel batch 10: double-click title bar = maximise

## Naya

- **Title bar pe double-click** (400 ms ke andar do click) -> window maximise / restore
  (Windows jaisa). Single click + drag pehle jaisa.
- `mono_ms()` se click timing, `LAST_CLICK_WIN` se wahi window check.

## Verify (QEMU)

- BIOS smoke 35/35, GUI smoke all passed

## Baaki (batch 11)

- window open/close/minimise animations, settings sections, file manager GUI,
  Zinkyte HTML view, installer wizard GUI, lock screen
