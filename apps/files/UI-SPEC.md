# Files — Paper Glass split-pane UI specification

- Default view is a two-pane file manager with independent navigation state per pane.
- Each pane has a location field, breadcrumb path, sortable list, and selection state.
- A central divider separates panes; keyboard focus and active-pane state are visible.
- Window chrome: 32px frosted title bar; panel surfaces are ivory/white with rounded
  corners and subtle 8px shadow bounds.
- Taskbar/dock remains 46px high; tray text is `#0F172A`, active bar is `#1D4ED8`.
- Boundary: `apps/files` owns filesystem view state and file operations; shell services
  own drawing and input routing. No direct framebuffer imports or `/dev/fb0`.
