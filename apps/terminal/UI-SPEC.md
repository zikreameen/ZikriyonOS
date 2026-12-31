# Terminal — Paper Glass UI specification

- 32px frosted title bar with a rounded terminal icon tile.
- Monospaced content area with explicit foreground/background contrast and selection.
- Terminal process/session state is owned by the app; window composition and cursor
  presentation are delegated to shell services.
- App code must not import framebuffer modules or open `/dev/fb0`.
