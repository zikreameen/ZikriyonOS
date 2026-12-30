# ZikriyonOS 9.2.0 — performance fix: no more lag/hang in the desktop

## Problem

Har mouse move event (EV_REL) pe `draw_all()` chalta tha — poora screen redraw:
gradient wallpaper + widgets (/proc/meminfo, /proc/loadavg, /proc/uptime, /proc/net/route,
battery) + logo decode + double buffer blit. 100+ events/sec = 100+ full redraws/sec ->
desktop bahut slow / hang jaisa.

## Fix

- **Deferred redraw**: `draw_all()` ab sirf `DRAW_PENDING = true` karta hai; asli draw
  (`draw_now()`) poll loop ke top pe ek baar hota hai — har poll cycle me max 1 redraw
  (event batch ke baad), per-event nahi.
- **sys_stats cache**: /proc reads (meminfo, loadavg, uptime) 1 second ke liye cached
  (mono_ms), har redraw pe file reads nahi.

## Verify (QEMU)

- BIOS smoke 35/35, GUI smoke all passed
