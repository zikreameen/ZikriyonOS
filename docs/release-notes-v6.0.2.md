# ZikriyonOS 6.0.2 — VirtualBox framebuffer: 1024x768 fallback entry

## Kya tha

v6.0.1 ka GRUB entry "VirtualBox / safe graphics 1280x800" sirf 1280x800x32 maangta tha.
VirtualBox ke VBE mode list me 1280x800 hamesha nahi hota -> GRUB koi mode set nahi kar pata
-> vesafb ko framebuffer nahi milta -> /dev/fb0 hi nahi banta -> `fb info` / `gui` fail.

## v6.0.2 me fix

- VirtualBox entry ab mode list deti hai: `set gfxpayload=1280x800x32,1024x768x32,800x600x32`
  (GRUB pehla available mode leta hai).
- Naya entry: **"VirtualBox / safe graphics 1024x768"** — `1024x768x32,800x600x32`
  (VirtualBox me 1024x768 pakka hota hai).
- QEMU verify: 1024x768 entry -> `fb info` -> `1024x768 bpp 32 stride 4096`.
