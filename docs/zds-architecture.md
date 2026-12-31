# Zikriyon Display Server (ZDS)

## Responsibility split

ZDS is the display coordination and authenticated client-event boundary. It owns:
- display-output metadata and primary-display selection;
- bounded keyboard, pointer and touch-device presence with lifecycle generations;
- logical surface registration for legacy WM and independent app clients;
- focus state and topmost-surface pointer targeting;
- bounded key, pointer, display and lifecycle event delivery;
- authenticated app sessions and generation-bound surface ownership through the IPC bridge.

ZDM owns per-window pixel buffers, composition, global z-order rendering, damage tracking and repaint policy. ZDS never draws pixels, owns framebuffer pointers or exposes framebuffer primitives to `apps/*`.

## Current implementation

- Fixed capacity: two display records, 14 logical surfaces (seven legacy WM slots plus seven app slots), and a bounded event queue.
- Display registration validates dimensions, pixel format, bits-per-pixel and minimum stride. Disconnect is idempotence-safe: an absent output cannot emit a duplicate removal; removing a secondary leaves the primary generation untouched; reconnecting the same slot receives a fresh generation. Both fixed-capacity display records are usable; clients receive connect/change/disconnect notifications. The first connected output becomes primary even when discovery does not nominate one, metadata refreshes preserve the current primary, explicit primary migration emits demotion/promotion events, and disconnecting the primary promotes the lowest-ID remaining connected output.
- Surface registration validates unique IDs and stable slots. Geometry, z-order, focus, visibility and lifecycle changes update the registry.
- Newly authenticated app clients receive the connected display and input-device snapshot; display connection events include the current primary flag so clients can reconstruct the topology without waiting for a later migration event.
- The WM currently owns evdev discovery, file descriptors and reads. Raw Linux x86_64 input_event records pass through the shared core/input decoder, which validates the exact 24-byte ABI record and timestamp range. The allocation-free input-service state machine defines three source identities, generation-safe connect/disconnect, normalized event records and a bounded 64-event FIFO; on pressure it evicts pointer-motion records before rejecting critical key/button events. This is a tested service core, not yet a separately running hardware daemon. The WM registers keyboard, pointer and touch-device availability and forwards input into ZDS with a registration generation; ZDS rejects stale generations after disconnect/reconnect. EOF and terminal read errors now retire the affected source, close its descriptor, advance its ZDS lifecycle generation and clear pointer capture through the normal disconnect path. The WM retries discovery for missing keyboard, pointer and touch sources every two seconds; a reopened source is registered as a fresh ZDS generation, so events associated with the old descriptor remain invalid. The physical input reader still lives in the WM rather than a standalone input service.
- Pointer routing selects the highest z-index visible surface under the pointer; button presses update focus. Key events route to the focused surface.
- Queue pressure coalesces stale pointer motion without crossing intervening critical events, enforces a per-client quota, and evicts motion before rejecting critical key/button/lifecycle events.
- Per-client event draining is allocation-free and preserves other clients' relative event order.
- The v1 protocol implements strict fixed-header and payload codecs, complete-frame encode/decode, exact payload sizing, bounded event batches and malformed-frame validation.
- A root-only AF_UNIX endpoint authenticates PID 1-managed root-owned peers with kernel SO_PEERCRED before decoding requests. It dispatches HELLO, surface create/update/destroy, focus, bounded pixel writes and capability-checked event reads.
- Server-generated opaque handles and generation-bound ZDM slot leases prevent clients from selecting slots or modifying another process's surfaces. Disconnect and exact PID/process-generation exit cleanup revoke grants, clear buffers, unregister surfaces and discard only that client's queued events.
- The static freestanding ZDS probe exercises three overlapping app surfaces, pixel uploads, focus, keyboard-event delivery and destruction. BIOS and UEFI GUI QEMU smoke workflows require the probe to exit successfully and validate compositor output.

## Deliberate limitations

- The live WM still registers only its active framebuffer as display 0. ZDS now supports a second display record and primary migration/failover at the topology-service layer, but physical multi-monitor enumeration, hotplug detection, independent scanout and window migration between real outputs are not implemented.
- The WM remains the physical evdev reader and event producer. The new service state machine is not yet wired into a standalone daemon or authenticated ZDS producer transport; driver-owned hotplug discovery remains outstanding.
- The probe is an integration client, not a complete interactive desktop application. Full application runtime integration, adversarial fuzzing and broader process-exit/disconnect race coverage remain.
- QEMU boot and framebuffer checks pass, but physical hardware and broad GPU/display-driver coverage remain unverified.

## Validation

Host CI covers display-format/stride validation, primary-display selection, input-device lifecycle, surface registration, duplicate IDs, focus rollback, topmost pointer routing, key delivery, unregister behavior, bounded queue pressure, motion coalescing/order, critical-event preservation, per-client isolation, protocol framing, SO_PEERCRED authentication, capability ownership, generation-safe leases, pixel writes, disconnect cleanup and process-exit revocation.

The regular main-branch CI run validates the userland, ZDM, ZDS, protocol, authentication, audio and process-registry suites. Kernel/initramfs/ISO builds and BIOS/UEFI/QEMU smoke tests are intentionally gated by the repository Actions variable `ZIKRIYONOS_ENABLE_KERNEL_ISO_BUILDS=true` and remain disabled during ZDM/ZDS development. Earlier QEMU acceptance runs are historical evidence, not validation of every later commit.