# ZikriyonOS 5.3.0 — naye GUI apps: notes (editor) + calc

## Naya

- **notes (editor)** — launcher item "Editor": type karo (letters, digits, space),
  Backspace, Enter = newline, **F2 = save** (`/root/notes.txt`), status line me
  "saved / unsaved". Text 30 chars pe wrap hota hai, amber block cursor.
- **calc** — launcher item "Calc": 0-9 aur + - * / (Shift+= = +), **Enter = evaluate**
  (precedence: * / pehle, phir + -), result bade font me "42 ="; Esc = clear.
- Launcher ab 8 items (Terminal, zos, Files, System, Settings, Editor, Calc, Quit),
  rail 7 items, 7 windows (z-order me 7).
- Internal: `calc_eval` — chhota recursive-descent parser (expr → term → factor).

## Verify (QEMU -vga std 1280x800)

- Editor: "hello world" + F2 save (docs/zikd-editor-v5.3.0.png), `/root/notes.txt` me text
- Calc: 12+30 Enter -> "42 =" (docs/zikd-calc-v5.3.0.png)
- transcript: docs/qemu-boot-test-v5.3.0.txt
