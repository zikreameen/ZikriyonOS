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

The live WM now synchronizes its seven window slots into ZDM, renders dirty windows
into independent transparent BGRA32 off-screen buffers, and replays the scene in
z-order under each active damage clip. The regional path flushes each clipped region
through `fb_flush_rect`; if a regional flush fails, it falls back to a complete scanout
copy. Cursor movement, window movement/resize, dock-only ticks, overlays, wallpaper,
and theme changes feed the bounded damage queue. ZDM records region count, repainted
pixels, scanout bytes, elapsed milliseconds, and whether the frame required a full
redraw.

This confirms code-path integration, not a hardware performance result. The elapsed
counter is millisecond-granularity and the fallback path can legitimately repaint the
whole screen. A benchmark report and final GUI runtime validation remain required
before making quantitative performance claims.
