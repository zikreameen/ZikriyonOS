# Zikriyon Display Manager (ZDM) Phase 2

## Ownership

ZDM owns window-surface state and composition policy:
- fixed-capacity surface slots matching the current seven-window WM limit;
- per-surface off-screen BGRA32 storage, geometry, stride, and screen-space origin;
- z-order, title, active/focus state, visibility, and dirty state;
- old/new geometry invalidation through the fixed-capacity core damage queue.

The existing WM remains the keyboard, pointer, touch, and window-lifecycle event owner during this migration. It mirrors its current state into ZDM so the renderer can be moved without changing the user-facing event model in one risky rewrite.

## Surface storage

Each visible surface receives a lazily allocated anonymous mapping sized for its window bounds plus the configured 8px shadow margin. Storage is BGRA32 and is zero-initialized. A resize grows the mapping safely and releases the old mapping with `munmap`. Surface slots are fixed; no Rust heap allocator or `std` is introduced.

## Damage contract

- Reuse `core/compositor::DirtyRects` and `SHADOW_PAD = 8`.
- Geometry changes invalidate both the previous and new bounds.
- Focus, z-order, visibility, and title changes mark the surface dirty.
- Screen-size changes and allocation failures request a safe full-screen redraw.
- Queue overflow retains the existing full-frame fallback.

## Current implementation status

This phase adds the surface registry, off-screen storage allocation, geometry/state synchronization from the WM, and CI enforcement that `shell/zdm` exists. The WM now renders dirty windows into independent BGRA32 surface buffers and composites them bottom-to-top over the desktop back buffer. Window focus/content changes mark the relevant surface dirty; geometry, stacking, visibility, and screen-size changes are mirrored into ZDM.

The WM now consumes the damage queue as repaint regions. For each clipped region it restores the desktop, composites all visible window surfaces in z-order, redraws shell overlays and the cursor through the same clip, and flushes only the affected scanout rows from the back buffer. Previous and current cursor footprints are invalidated. Dock changes invalidate the 46px dock strip. Unknown overlay transitions, wallpaper/theme changes, initial frames, and queue overflow use a safe full-screen redraw.

The current damage model is conservative: generic `draw_all()` invalidates the focused window, dock, and cursor; an active or recently closed overlay triggers a full-screen fallback. A one-second dock-only tick now updates the dock without marking the focused window or cursor dirty. ZDM records regions, repainted pixels, scanout bytes, elapsed milliseconds, and whether the frame used the full-screen fallback; the System Monitor displays these counters. These counters are instrumentation, not a benchmark claim.

Host-side CI tests cover rectangle clipping, shadow expansion, touching-region coalescing, off-screen rejection, queue overflow, surface allocation, movement damage, fixed-slot bounds, frame metric recording, framebuffer clip isolation, surface blitting, and region-only scanout copies. Remaining ZDM validation is deterministic multi-window occlusion coverage and repeatable repaint-area/bytes/time benchmarks. BIOS/UEFI/GUI smoke tests stay deferred until the final build window opens after ZDM and ZDS are complete.

Do not claim lower CPU use or scanout bandwidth until the integrated path is measured.

## ZDS boundary

ZDS (Zikriyon Display Server) remains a separate later component. It will own display-device coordination, application surface registration protocol, display events, and multi-display lifecycle. ZDM owns per-window state and composition. ZDS must not absorb ZDM's compositor responsibilities.
