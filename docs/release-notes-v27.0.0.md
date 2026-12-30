# ZikriyonOS 27.0.0 — Windows 11 feel batch 18: logo cache (performance)

## Naya

- **Logo PPM cache**: `fb_ppm("/usr/share/zikos/logo.ppm")` pehle har redraw pe file
  read + parse karta tha (65 KB buffer). Ab pehli baar read hota hai, phir
  `PPM_CACHE` se reuse — desktop/splash/About/ZikDM ke redraw fast.

## Verify (QEMU)

- BIOS smoke 35/35, GUI smoke all passed
