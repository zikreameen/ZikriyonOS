# ZikriyonOS 6.0.1 — VirtualBox stability (GUI ke liye framebuffer entry)

## Naya

- **GRUB menu me naya entry**: "ZikriyonOS 6.0.1 (VirtualBox / safe graphics 1280x800)"
  - `set gfxpayload=1280x800x32` + `nomodeset` -> vesafb (BIOS) / efifb (UEFI) = /dev/fb0
  - VirtualBox (VMSVGA) me ab `gui` / ZikD desktop chalta hai (pehle Safe Console me
    sirf text console tha, /dev/fb0 nahi tha)
  - QEMU verify: entry select -> prompt -> `fb info` -> `1280x800 bpp 32 stride 5120`
- **Better error message**: `gui`/`fb`/`ZikDM` jab /dev/fb0 na mile to batate hain ki
  GRUB menu se "VirtualBox / safe graphics 1280x800" entry chuno.
- docs/virtualbox-guide.md §9 — VirtualBox display setting ke hisaab se kaun sa entry.

## VirtualBox test steps

1. ISO `ZikriyonOS-v6.0.1.iso`, Memory 2048 MB, Processors 2, Display **VMSVGA 128 MB**
   (3D off), EFI Off (pehle BIOS se).
2. Start -> GRUB menu -> **"ZikriyonOS 6.0.1 (VirtualBox / safe graphics 1280x800)"**.
3. Prompt -> `fb info` (1280x800 bpp 32) -> `gui` -> desktop.
4. GUI ke andar: F1 launcher, Tab focus, terminal me `uname`, F5 maximise, Esc quit.
5. `ziktest` -> 31 checks; `gui on` + `persist` se boot pe desktop.
