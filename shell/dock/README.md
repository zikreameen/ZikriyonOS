# Dock

The dock is a shell-owned surface. Its current rendering and input handling remain
inside the existing window-manager implementation while the extraction boundary is
stabilized. Future dock code must call shell/window-manager interfaces and must not
write to /dev/fb0 or invoke framebuffer primitives directly.

## Paper Glass visual contract

- Keep the dock at 46 px high.
- Render the right-side status chips on solid #0F172A with white, compact labels.
- Use #1D4ED8 for the active-window indicator.
- Keep app launchers compact and preserve the shell-owned rendering boundary.
