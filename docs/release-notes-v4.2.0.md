# ZikriyonOS 4.2.0 — ZikD terminal window + mouse (drag)

## Naya

- **Terminal window** — ZikD ka pehla real app: `zik-sh — terminal` window. Type karo,
  Enter dabao, command chalti hai (zik-sh builtins) aur output usi window me dikhta hai
  (output /tmp/guiterm.out me redirect hota hai, phir last 8 lines window me).
- **Mouse** — evdev mouse device (`name` me "mouse"), cursor (amber arrow), click se window
  focus, **title bar pe click + drag se window move**, release pe drop.
- **Console graphics mode** — `gui` start pe KDSETMODE = KD_GRAPHICS (0x4B3A) se fbcon text
  overdraw band, exit pe KD_TEXT wapas — GUI saaf dikhta hai.
- Keys: terminal focused ho to letters/digits type hote hain, Backspace, Enter = run;
  Tab = next window; arrows = focused window move; terminal focus na ho to q/Esc = quit.

## Verify (QEMU -vga std 1280x800)

- `gui` -> terminal window -> sendkey `u n a m e ret` -> window me
  "Linux ZIKOS 7.3.11-ZIKOS #5 ..." (docs/zikd-terminal-v4.2.0.png)
- mouse_move + mouse_button 1 + move + release -> zos window move + focus
  (docs/zikd-drag-v4.2.0.png)
- transcript: docs/qemu-boot-test-v4.2.0.txt
