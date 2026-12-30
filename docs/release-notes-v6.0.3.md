# ZikriyonOS 6.0.3 — direct desktop boot + mouse speed fix

## Naya

- **GRUB entry "ZikriyonOS 6.0.3 (Desktop — direct ZikD)"** — kernel cmdline pe `zikgui`
  flag -> zik-init shell se pehle seedha ZikD desktop kholta hai (Windows jaisa boot to
  desktop). Framebuffer modes ka fallback: `1280x800x32,1024x768x32,800x600x32` + nomodeset.
  (Console entries pehle jaise hain — shell prompt.)
- **Mouse speed fix** — VirtualBox ka PS/2 mouse bade deltas bhejta hai (pointer tez bhagta
  tha): ab `value/2` (half speed) + per-event clamp 24 px.
- `zikgui` cmdline flag main.rs me: /proc/cmdline me "zikgui" ho to gui autostart.

## Verify (QEMU)

- Desktop entry: `display server starting` at boot, shell prompt nahi aata -> screendump me
  desktop (docs/zikd-direct-boot-v6.0.3.png)
- BIOS smoke 35/35, GUI smoke all passed
