# ZikriyonOS 4.5.0 — files window: `..` up + file viewer + desktop right-click menu

## Naya

- **`..` entry** — files window me pehli entry `..` (jab "/" pe nahi ho): Enter se ek
  directory upar. Up/Down selection, Enter = directory kholo ya file dikhao.
- **File viewer** — file par Enter: overlay me file ka content (pehli 14 lines) + naam;
  Esc / Enter / q se band. (Isse `cat` ke bina hi /etc/zikrc, os-release padh sakte ho.)
- **Desktop right-click menu** — desktop pe right-click (BTN_RIGHT): menu (Terminal, Files,
  Close menu); Up/Down + Enter ya mouse click se choose, Esc band karta hai.
  Note: automated QEMU test me right-click HMP `mouse_button 4` se confirm nahi hua —
  manual VM pe check karna hai.

## Verify (QEMU -vga std 1280x800)

- files /etc: pehli entry `..` (docs/zikd-dotdot-v4.5.0.png)
- down + Enter on zikrc -> viewer overlay (docs/zikd-viewer-v4.5.0.png)
- transcript: docs/qemu-boot-test-v4.5.0.txt
