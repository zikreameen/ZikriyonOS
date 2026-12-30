# ZikriyonOS 6.0.4 — boot splash, clean desktop, shortcut overlay, mouse speed

## Naya

- **Boot splash** — boot pe (Desktop entry) pehle ZikriyonOS logo + progress bar (~1.4 s),
  Windows jaisa; uske baad desktop. `splash` builtin se bhi dikha sakte ho.
  (Framebuffer na ho to splash chup-chaap skip ho jata hai.)
- **Clean desktop** — pehle 7 windows khul jate the; ab sirf **terminal** window khula hai,
  baaki launcher (F1) se kholte ho (Terminal, zos, Files, System, Settings, Editor, Calc, Quit).
- **F12 — shortcut keys overlay** — saare shortcuts ek jagah:
  F1 launcher, F2 save (editor), F4 close, F5 maximise, F12 help, Tab focus, arrows move,
  mouse drag/resize, right-click menu, Esc/q quit.
- **Mouse speed** — v6.0.3 me half kar diya tha (bahut dheema laga) -> ab **3/4 speed**
  (value*3/4, per-event clamp 40 px).
- **Focus loops** — 7 windows ke liye `k > 4` bug fix (`k > 6`), Tab/F4 focus sahi se
  next visible window pe jata hai.

## Verify (QEMU)

- Desktop entry -> splash (docs/zikos-splash-v6.0.4.png) -> clean desktop, sirf terminal
  window (docs/zikd-clean-desktop-v6.0.4.png)
- F12 -> shortcut overlay (docs/zikd-shortcuts-v6.0.4.png)
- BIOS smoke 35/35, GUI smoke all passed
