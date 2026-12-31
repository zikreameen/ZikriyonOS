# Dock

The dock is a shell-owned surface. Its current rendering and input handling remain
inside the existing window-manager implementation while the extraction boundary is
stabilized. Future dock code must call shell/window-manager interfaces and must not
write to /dev/fb0 or invoke framebuffer primitives directly.
