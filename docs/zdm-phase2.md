# Zikriyon Display Manager (ZDM)

## Ownership

ZDM owns per-window pixel storage and composition policy:
- fixed-capacity surface registry with 14 slots;
- slots 0-6 are reserved for the legacy window manager;
- slots 7-13 are leased to authenticated ZDS application clients;
- BGRA32 off-screen storage, geometry, stride, origin, visibility, focus and z-order;
- fixed-capacity damage tracking and clipped repaint policy.

The WM still handles local desktop shortcuts, pointer-coordinate normalization and legacy window interactions. The supervised `zik-inputd` process publishes physical keyboard, pointer and touch events over authenticated ZIN1 IPC; ZDS validates source generations and routes app-facing events. The supervised input daemon owns physical evdev descriptors and forwards records to WM FIFO bridges for local UI handling; independent app surfaces receive authenticated ZDS events. Apps never receive framebuffer pointers or direct compositor access.

## Surface storage and ownership

Surface buffers are lazily allocated anonymous mappings and zero-initialized. Resizes and teardown release old storage safely. Application slots are assigned by a server-side allocator and represented by generation-tagged leases bound to client and process generations. Applications cannot choose compositor slots or opaque surface IDs.

Releasing an exact app lease clears its pixel buffer, hides the surface, and prevents stale owners from modifying a later allocation. Pixel writes are bounded and copied into ZDM-owned BGRA32 storage.

## Composition and damage

The compositor replays visible WM and app surfaces in one global z-order. WM and app slot ranges remain disjoint for ownership, while their windows can be interleaved in the stack. Desktop overlays, dock and cursor remain above the window stack.

Geometry changes invalidate old and new bounds. Focus, stacking, visibility and content changes mark relevant surfaces dirty. The WM consumes clipped damage regions, restores desktop pixels, composites intersecting surfaces, redraws overlays/cursor through the clip, and flushes affected scanout rows. Unknown overlay transitions, initial frames, wallpaper/theme changes and damage-queue overflow retain a safe full-screen fallback.

ZDM records region count, repainted pixels, scanout bytes, elapsed milliseconds and full-redraw status. These are instrumentation, not proof of a performance improvement.

## Validation completed

Host-side CI covers rectangle clipping, shadow expansion, damage coalescing/overflow, surface allocation and movement, fixed-slot bounds, app lease ownership and generation safety, pixel-write bounds, buffer zeroization, global z-order, framebuffer clip isolation, surface blitting and region-only scanout copies.

The current BIOS, UEFI and GUI QEMU acceptance suite verifies three overlapping ZDS app surfaces, a centered pointer target, bounded partial damage, keyboard and pointer-button delivery, and successful probe exit. Main-branch CI now rebuilds the checkout's kernel/ISO and runs BIOS, UEFI and GUI QEMU smoke tests on every update; each result applies only to the exact commit it tested.

## Remaining work before ZDM is considered complete

- Run repeatable repaint-area, scanout-byte and elapsed-time benchmarks across representative window movement, resize, focus, dock and overlay workloads.
- Reduce conservative full-screen fallbacks where correctness can be preserved, and add regression tests for each optimized transition.
- Validate on physical display hardware and additional resolutions; QEMU success is not a substitute for real hardware coverage.

Do not claim lower CPU use or scanout bandwidth until measured benchmarks support it.

## ZDS boundary

ZDS owns display coordination, authenticated application surface lifecycle and client-event delivery. ZDM remains the sole owner of per-window pixel buffers, composition, z-order rendering and damage policy.

## Dirty-region workload microbenchmarks

The CI job `ZDM dirty-region workload microbenchmarks` runs a deterministic host-side
microbenchmark over representative 1920x1080 movement, resize, focus, dock and overlay
damage patterns. It reports elapsed nanoseconds per frame, average damage regions,
average repainted pixels and full-redraw fallback count. The benchmark also asserts that
these representative workloads remain within the fixed region bound and do not trigger
the full-screen fallback.

This isolates dirty-region geometry and coalescing cost. It is not an end-to-end
framebuffer/compositor benchmark: it does not measure real pixel blending, fbdev scanout,
GPU acceleration, physical display latency, or input-to-photon latency. Those require
the live backend and physical hardware measurements. No CPU or bandwidth improvement
claim should be inferred from this microbenchmark alone.
