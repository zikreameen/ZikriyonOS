# Settings — Paper Glass UI specification

- Window: rounded white/ivory surface, thin cool-grey border, soft 8px shadow.
- Title bar: frosted sky tint, exactly 32px high; icon tile uses the shared rounded
  colored-tile treatment.
- Layout: left navigation rail (Appearance, Display, Network, Sound, About) and a
  right-hand scrollable settings pane.
- Controls: 40px minimum row height, clear labels, visible focus/selection state.
- Accent: Paper Glass active state `#1D4ED8`; primary text `#0F172A`.
- Boundary: settings state and persistence live in `apps/settings`; drawing is
  requested through shell/window-manager services. No framebuffer imports or paths.
