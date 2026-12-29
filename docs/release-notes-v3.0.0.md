# ZikriyonOS 3.0.0 — "ZikriyonOS" brand, naya logo, zos package manager

## Naya

- **Naya logo** (Designer.png) — 80x80 224-color kernel boot logo (`kernel/assets/logo_zikos.ppm`,
  patch `0001-zikos-boot-logo.patch`), kernel `7.3.11-ZIKOS #6`. Yehi logo boot pe dikhta hai
  aur `zikfetch` me bhi.
- **`zos` package manager** — ZikriyonOS ka apna, apt nahi:
  - `zos list` — /zos/repo ke packages (name, version, status, desc)
  - `zos search TEXT`, `zos info NAME`
  - `zos install NAME` — package ke `bin/*.zik` files ko `/usr/bin` me daalta hai,
    list `/var/lib/zos/installed/NAME` me
  - `zos installed`, `zos remove NAME`
- **Installed commands by name** — `/usr/bin/<name>.zik` scripts ab command ki tarah chalte hain
  (unknown command -> /usr/bin/<cmd>.zik source hota hai), e.g. `zos install hello` -> `hello`.
- **Bundled packages** (ISO me): `hello`, `sysinfo`, `motd`, `zikcalc`.

## Verify (v3.0.0 ISO)

- BIOS smoke: 35/35, UEFI smoke: all passed
- zos: list (4 packages), info hello, install hello -> `/usr/bin/hello.zik`, `hello` ->
  "Hello from ZikriyonOS! (hello package, installed with zos)", installed -> sysinfo, hello,
  search calc -> zikcalc, remove hello -> command not found
- docs: qemu-boot-test-v3.0.0.txt, qemu-boot-test-v3.0.0-zos.txt

## Abhi bhi baaki (Ubuntu jaisa "sab kuch")

- GUI (v4.0.0): fbdev/DRM graphics, evdev input, window manager, terminal emulator, apps
- partition table + BIOS disk boot, installer UI
- zos repo internet se (abhi sirf ISO ke /zos/repo se)
- permission enforcement, background processes, quoting/command substitution
