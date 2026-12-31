# Zinkyte Browser — Paper Glass UI specification

- Browser chrome uses a 32px frosted title bar and a compact navigation row below it.
- Navigation row: back, forward, reload, address/search field, and page status.
- Content area is isolated from browser chrome; loading, offline, and certificate
  states have distinct text and icon treatments.
- Use the Paper Glass sky/ivory surfaces, `#0F172A` text, and `#1D4ED8` focus.
- Boundary: `apps/zinkyte` owns tabs, navigation state, and browser policy. Rendering
  is delegated to a shell/browser-renderer service. No framebuffer imports or paths.
