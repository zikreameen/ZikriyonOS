# ZikriyonOS 4.4.0 — window buttons (close / minimise) + files navigation

## Naya

- **Window buttons** — har window ke title bar me do angular buttons:
  - **x** (close) — window band (launcher se dobara khul jata hai)
  - **—** (minimise) — window title bar tak collapse, dobara click pe restore
  - Mouse click se dono kaam karte hain; **F4** = focused window close (keyboard)
- **Files navigation** — files window me Up/Down se selection (highlight), Enter se
  directory me jao (listing + title me naya path, e.g. "files — /etc"), `..` se wapas
- **Focus** — Tab closed windows ko skip karta hai; close pe focus next visible window pe
- **Launcher** — Files / Terminal / zos / System choose karne se band window dobara khulti hai

## Verify (QEMU -vga std 1280x800)

- files window: down down -> selection highlight (docs/zikd-files-nav-v4.4.0.png)
- F4 -> files window band, focus terminal pe (docs/zikd-close-v4.4.0.png)
- launcher -> Files -> window wapas khul gaya (focused)
- transcript: docs/qemu-boot-test-v4.4.0.txt
