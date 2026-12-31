# Launcher

The launcher is a shell-owned feature. Its current rendering and input handling remain
inside the existing window-manager implementation pending a behavior-preserving
extraction. New launcher logic must use shell/window-manager interfaces, never raw
framebuffer access.
