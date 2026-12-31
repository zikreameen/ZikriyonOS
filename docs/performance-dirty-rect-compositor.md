# Dirty-rectangle compositor

## Scope

This PR introduces a fixed-capacity, allocation-free damage-region primitive in
`core/compositor`. The WM remains the sole owner of framebuffer presentation;
`apps/*` submit invalidation through shell services and must not import
`core::fb`, `framebuffer::`, or open `/dev/fb0`.

## Geometry contract

- `SHADOW_PAD = 8px`, matching `themes/paper-glass/tokens.toml`.
- Damage is expanded by the shadow pad before clipping to the framebuffer.
- Touching or overlapping rectangles are coalesced.
- The fixed queue holds 16 regions. Queue overflow requests a safe full-screen redraw.
- Empty and off-screen damage is ignored; arithmetic saturates to avoid wraparound.

## Paper Glass redraw surfaces

| Surface | Geometry / token |
|---|---|
| Frosted title bar | 32px high; invalidate the full title bar plus 8px shadow margin |
| Window body | Invalidate changed body rows/controls, expanded by 8px |
| Dock/taskbar | 46px high; repaint the complete dock strip when its state changes |
| Tray | Text color `#0F172A` |
| Active indicator | `#1D4ED8` |

The taskbar rectangle is `(0, screen_height - 46, screen_width, 46)`. Window
damage must include both the previous and new window bounds when moving or resizing.

## Frame composition order

1. Restore the damaged background region.
2. Repaint intersecting window shadows and surfaces in z-order.
3. Repaint intersecting overlays (launcher, notifications, quick settings).
4. Repaint the cursor at its new position; invalidate its previous 19x19 footprint.
5. Flush only the resulting clipped regions to the scanout framebuffer.

A full-screen redraw remains the correctness fallback for first frame, theme changes,
resize/mode changes, unknown damage, and dirty-queue overflow.

## Integration status

The geometry queue is implemented and compiled as a public no_std core module. The
existing WM still uses its established full-frame composition/flush path in this
stage. Wiring region-scoped background restore and layer repaint is the next measured
step; do not claim reduced scanout bandwidth until that integration is benchmarked.
