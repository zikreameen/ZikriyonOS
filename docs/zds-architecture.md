# Zikriyon Display Server (ZDS)

## Responsibility split

ZDS is the display coordination and client-event boundary. It owns:
- display-output metadata and primary-display selection;
- logical client and surface registration, keyed by stable WM slot;
- focus state and topmost-surface pointer targeting;
- bounded key/pointer/display event delivery;
- display and surface lifecycle generations.

ZDM remains the owner of per-window pixel buffers, window composition, z-order rendering, damage tracking, and repaint policy. ZDS never draws pixels, owns framebuffer pointers, or exposes framebuffer primitives to `apps/*`.

## Current implementation

- Fixed capacity: two display records, seven logical surfaces, and a 32-entry event ring.
- Display registration validates dimensions, pixel format, bits-per-pixel, and minimum stride.
- Surface registration validates unique IDs and stable WM slots; geometry, z-order, focus, visibility, and lifecycle changes update the registry.
- Pointer routing selects the highest z-index visible surface under the pointer; button presses update focus. Key events route to the focused surface.
- Queue overflow is bounded and counted; it never overwrites unread events.
- The current WM publishes one framebuffer display and mirrors its seven legacy window slots as logical ZDS clients. These client IDs are temporary stable logical IDs, not process IDs.

## Deliberate limitations

The event queue and routing API are implemented, but independent application processes do not yet have a syscall/IPC endpoint to consume their events. The current WM remains the input-device reader and event producer. A later IPC transport must preserve the fixed-capacity protocol and must not move composition or framebuffer access into ZDS.

Only one display is currently registered by the WM. The second display slot is reserved for future multi-display work; no hotplug or multi-monitor behavior is claimed.

## Validation

Host-side CI tests cover display-format/stride validation, primary-display selection, surface registration, duplicate IDs, focus transitions, topmost pointer routing, key delivery, unregister behavior, and bounded event-queue overflow.

The final kernel/ISO and BIOS/UEFI/GUI smoke tests remain paused until ZDM and ZDS development is complete.
