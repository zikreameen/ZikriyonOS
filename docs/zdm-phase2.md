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

The composition and scanout path still performs a full-frame desktop redraw and full back-buffer flush. The damage queue is connected to geometry/state changes but is currently cleared only after that safe full-frame redraw. Region-clipped background restore and partial scanout are not yet active.

The next ZDM integration change must:
1. make background, surface composition, overlays, and cursor painting respect a clipped damage region;
2. invalidate both previous and new cursor footprints;
3. keep dock/tray-only updates local while preserving a full-frame fallback for unknown damage and queue overflow;
4. add deterministic tests for clipping, overlap/coalescing, overflow, movement, occlusion, and taskbar-only damage;
5. measure repaint area, bytes copied, and elapsed time before claiming performance improvements.

Do not claim lower CPU use or scanout bandwidth until the integrated path is measured.

## ZDS boundary

ZDS (Zikriyon Display Server) remains a separate later component. It will own display-device coordination, application surface registration protocol, display events, and multi-display lifecycle. ZDM owns per-window state and composition. ZDS must not absorb ZDM's compositor responsibilities.
