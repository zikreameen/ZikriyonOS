# Zikriyon Display Manager (ZDM)

## Ownership

ZDM owns per-window pixel storage and composition policy:
- fixed-capacity surface registry with 14 slots;
- slots 0-6 are reserved for the legacy window manager;
- slots 7-13 are leased to authenticated ZDS application clients;
- BGRA32 off-screen storage, geometry, stride, origin, visibility, focus and z-order;
- fixed-capacity damage tracking and clipped repaint policy.

The WM remains the keyboard, pointer, touch, and legacy window-lifecycle orchestrator. It mirrors its own surfaces into ZDM. Independent app surfaces enter through the authenticated ZDS bridge; apps never receive framebuffer pointers or direct compositor access.

## Surface storage and ownership

Surface buffers are lazily allocated anonymous mappings and zero-initialized. Resizes and teardown release old storage safely. Application slots are assigned by a server-side allocator and represented by generation-tagged leases bound to client and process generations. Applications cannot choose compositor slots or opaque surface IDs.

Releasing an exact app lease clears its pixel buffer, hides the surface, and prevents stale owners from modifying a later allocation. Pixel writes are bounded and copied into ZDM-owned BGRA32 storage.

## Composition and damage

The compositor replays visible WM and app surfaces in one global z-order. WM and app slot ranges remain disjoint for ownership, while their windows can be interleaved in the stack. Desktop overlays, dock and cursor remain above the window stack.

Geometry changes invalidate old and new bounds. Focus, stacking, visibility and content changes mark relevant surfaces dirty. The WM consumes clipped damage regions, restores desktop pixels, composites intersecting surfaces, redraws overlays/cursor through the clip, and flushes affected scanout rows. Unknown overlay transitions, initial frames, wallpaper/theme changes and damage-queue overflow retain a safe full-screen fallback.

ZDM records region count, repainted pixels, scanout bytes, elapsed milliseconds and full-redraw status. These are instrumentation, not proof of a performance improvement.

## Validation completed

Host-side CI covers rectangle clipping, shadow expansion, damage coalescing/overflow, surface allocation and movement, fixed-slot bounds, app lease ownership and generation safety, pixel-write bounds, buffer zeroization, global z-order, framebuffer clip isolation, surface blitting and region-only scanout copies.

The integrated BIOS, UEFI and GUI QEMU smoke workflow has passed on pushes to `main`. GUI acceptance verifies three overlapping ZDS app surfaces by sampling their expected framebuffer colors, checks that the sampled frame used bounded partial damage rather than a full-screen redraw, injects keyboard input, and requires the static ZDS probe to exit successfully after its surface lifecycle.

## Remaining work before ZDM is considered complete

- Run repeatable repaint-area, scanout-byte and elapsed-time benchmarks across representative window movement, resize, focus, dock and overlay workloads.
- Reduce conservative full-screen fallbacks where correctness can be preserved, and add regression tests for each optimized transition.
- Validate on physical display hardware and additional resolutions; QEMU success is not a substitute for real hardware coverage.

Do not claim lower CPU use or scanout bandwidth until measured benchmarks support it.

## ZDS boundary

ZDS owns display coordination, authenticated application surface lifecycle and client-event delivery. ZDM remains the sole owner of per-window pixel buffers, composition, z-order rendering and damage policy.