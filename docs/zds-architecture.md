# Zikriyon Display Server (ZDS)

## Responsibility split

ZDS is the display coordination and client-event boundary. It owns:
- display-output metadata and primary-display selection;
- bounded keyboard, pointer, and touch-device presence registry with lifecycle generations;
- logical client and surface registration, keyed by stable WM slot;
- focus state and topmost-surface pointer targeting;
- bounded key/pointer/display event delivery;
- display and surface lifecycle generations.

ZDM remains the owner of per-window pixel buffers, window composition, z-order rendering, damage tracking, and repaint policy. ZDS never draws pixels, owns framebuffer pointers, or exposes framebuffer primitives to `apps/*`.

## Current implementation

- Fixed capacity: two display records, seven logical surfaces, and a 32-entry event ring.
- Display registration validates dimensions, pixel format, bits-per-pixel, and minimum stride.
- Surface registration validates unique IDs and stable WM slots; geometry, z-order, focus, visibility, and lifecycle changes update the registry.
- The live WM registers keyboard, pointer, and touch device availability with ZDS at desktop startup.
- The live WM now forwards keyboard press/release, mouse movement/buttons, and touchscreen movement into ZDS routing; existing WM interaction remains active during this transition.
- Pointer routing selects the highest z-index visible surface under the pointer; button presses update focus. Key events route to the focused surface.
- Queue pressure coalesces repeated pointer-motion samples for the same client/surface and evicts stale motion before rejecting a key, button, or lifecycle event. If the queue contains only non-coalescible events, the incoming event is rejected and the drop counter increments.
- An allocation-free per-client drain API lets an in-process client retrieve only its own events into caller-provided fixed storage while preserving other clients' relative event order.
- `shell/zds/protocol.rs` implements v1 fixed-header and request-payload codecs, complete-frame encode/decode, exact payload sizing, bounded event batches, geometry/format/handle checks, and reserved-flag validation. These are serialization primitives, not a live IPC transport.
- The current WM publishes one framebuffer display and mirrors its seven legacy window slots as logical ZDS clients. These client IDs are temporary stable logical IDs, not process IDs.

## Deliberate limitations

The event queue, input routing, and per-client drain API are implemented. The current WM remains the input-device reader and event producer. Independent application processes still do not have a syscall/IPC endpoint to invoke the drain API; this is the remaining process-isolation gap. The authenticated process IPC prerequisites, wire contract, ownership rules, and implementation gates are specified in [zds-ipc-contract.md](zds-ipc-contract.md). A later IPC transport must preserve the fixed-capacity protocol and must not move composition or framebuffer access into ZDS.

Only one display is currently registered by the WM. The second display slot is reserved for future multi-display work; no hotplug or multi-monitor behavior is claimed.

## Validation

Host-side CI tests cover display-format/stride validation, primary-display selection, input-device lifecycle, surface registration, duplicate IDs, focus transitions, topmost pointer routing, key delivery, unregister behavior, bounded event-queue overflow, pointer-motion coalescing, critical-event preservation, per-client event isolation, and output-buffer capacity handling.

The final kernel/ISO and BIOS/UEFI/GUI smoke tests remain paused until ZDM and ZDS development is complete.
