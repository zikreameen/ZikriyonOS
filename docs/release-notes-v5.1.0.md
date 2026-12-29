# ZikriyonOS 5.1.0 — window management (maximise, z-order, resize, double buffer)

## Naya

- **Maximise** — title bar ka naya button (□) ya **F5**: focused window poora area (rail ke
  right) bhar leta hai; dobara F5 / button pe purani jagah wapas.
- **Z-order** — windows ka order (ORDER array): jo window focus hoti hai wo sabse upar
  draw hoti hai (click, Tab, F5 se raise). Pehle overlap galat dikhta tha, ab theek.
- **Resize** — window ke bottom-right corner pe 16x16 handle: drag se size (min 200x120).
- **Double buffering** — poora frame pehle back buffer (anonymous mmap) me banta hai, phir
  ek blit se framebuffer pe — flicker band.
- Status line update: Tab focus, F1 apps, F4 close, F5 maximise, drag/corner move/resize, Esc quit.

## Verify (QEMU -vga std 1280x800)

- F5 -> terminal maximised, sabse upar (docs/zikd-maximise-v5.1.0.png)
- zos title pe click -> zos upar + focused (docs/zikd-zorder-v5.1.0.png)
- transcript: docs/qemu-boot-test-v5.1.0.txt
