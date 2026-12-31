# App Store / zikpkg — Paper Glass UI specification

- Store window uses the shared 32px frosted title bar and rounded white content panel.
- Main view: featured strip, category rail, searchable package list, and package detail
  pane with version, source, size, and install state.
- Package actions call the `packages/zikpkg` service; the UI never shells out to
  package internals or writes to the framebuffer.
- Selected package uses `#1D4ED8`; primary text uses `#0F172A`.
- Trust UI must display repository/source identity and checksum verification state.
- Boundary: `apps/store` owns view state; `packages/zikpkg` owns package operations.
  No `core::fb`, `framebuffer::`, or `/dev/fb0` access.
