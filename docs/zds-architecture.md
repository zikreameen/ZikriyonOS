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
- A standalone freestanding `zik-inputd` binary now discovers keyboard, pointer and touch evdev nodes under `/sys/class/input`, reads the Linux x86_64 24-byte input_event ABI, and publishes normalized ZIN1 source/event frames over a dedicated local stream socket. It retries initial device discovery and server connection, rescans missing devices on a one-second poll timeout, and advances nonzero source generations on reconnect. PID 1 launches it under the reserved `PROCESS_APP_ID_INPUT_SERVICE` identity and restarts an exited instance with a one-second backoff. The dedicated listener uses a root-only socket, checks SO_PEERCRED against the live PID 1 process registry before decoding, permits one producer, and retires exact source generations on disconnect/process exit. ZDS translates producer generations into its own device generations and forwards authenticated keyboard events to the focused app client. Pointer motion, pointer buttons and touch coordinates/buttons are also dispatched from the producer queue after the WM applies its existing cursor and touch-coordinate normalization. The daemon is the exclusive physical evdev reader for all three device classes. It forwards raw 24-byte records to three root-only WM FIFO bridges so existing desktop shortcut, pointer and touch handlers can retain their policy without reopening physical devices. The WM briefly opens the touch device before daemon startup only to query ABS calibration ranges, then closes it before the daemon takes ownership.
- Pointer routing selects the highest z-index visible surface under the pointer; button presses update focus. Key events route to the focused surface.
- Queue pressure coalesces stale pointer motion without crossing intervening critical events, enforces a per-client quota, and evicts motion before rejecting critical key/button/lifecycle events.
- Per-client event draining is allocation-free and preserves other clients' relative event order.
- The v1 protocol implements strict fixed-header and payload codecs, complete-frame encode/decode, exact payload sizing, bounded event batches and malformed-frame validation.
- A root-only AF_UNIX endpoint authenticates PID 1-managed root-owned peers with kernel SO_PEERCRED before decoding requests. It dispatches HELLO, surface create/update/destroy, focus, bounded pixel writes and capability-checked event reads.
- Server-generated opaque handles and generation-bound ZDM slot leases prevent clients from selecting slots or modifying another process's surfaces. Disconnect and exact PID/process-generation exit cleanup revoke grants, clear buffers, unregister surfaces and discard only that client's queued events.
- The static freestanding ZDS probe exercises three overlapping app surfaces plus a centered pointer target, pixel uploads, focus, keyboard and pointer-button delivery, and destruction. BIOS and UEFI GUI QEMU smoke workflows require the probe to exit successfully and validate compositor output.


## Dedicated input-producer transport contract

The next transport boundary is separate from the app-surface socket. It must not
reuse the app HELLO/session path or let a producer create surfaces. The reserved
PID 1 process identity is `PROCESS_APP_ID_INPUT_SERVICE` (`0x0100`), and the
only accepted peer identity is the kernel-reported `SO_PEERCRED` tuple matched
to that exact live process record, including its nonzero process generation.

The producer endpoint is a single-writer local stream socket with root-only
filesystem permissions. Authentication happens immediately after accept and
before any ZIN1 bytes are decoded. A second simultaneous producer is rejected.
The connection owns one `InputProducerHub`; EOF, read failure, explicit process
exit, or malformed protocol input closes that connection and retires all source
incarnations owned by its exact PID/generation. A restarted process must establish
a new authenticated connection.

ZIN1 remains a byte-stream protocol, not a packet protocol. The receiver must
preserve partial frames across reads, process coalesced frames in order, and
never treat a short read as a complete message. The decoder's consumed-byte
count is authoritative; any unconsumed suffix must be fed again before another
socket read. Source-connected frames establish the producer's source ID, device
kind and nonzero generation. Events are accepted only while that exact source
incarnation is active and its device kind matches. Source-disconnected frames
retire only the matching generation and discard its queued events.

The server must translate producer source IDs into ZDS-owned input-device IDs
and generations rather than assuming the producer's generation is a ZDS
registration token. Keyboard events are routed only after the translation is
validated. Pointer and touch routing must preserve their existing WM semantics
(coalescing, capture, button-release cleanup and coordinate normalization);
they must not be forwarded as raw untrusted coordinates without validation.

### Integration gates

1. Add integration tests for the live socket server: unauthorized and
   duplicate producers, fragmented/coalesced streams, malformed frames,
   source-generation replay, producer exit and restart races.
2. Replace the transitional raw-event FIFO bridge with a versioned WM input
   event channel, preserving the current keyboard shortcut and pointer policy.
3. Add live-socket integration coverage for pointer capture, touch release,
   source-generation replay, producer exit and restart races.
4. Extend the BIOS/UEFI/QEMU GUI smoke probe to verify daemon-originated keyboard,
   pointer and touch event delivery to authenticated app surfaces.
5. Add device capability discovery for multi-keyboard, multi-pointer and
   multitouch devices instead of the current one-source-per-kind limit.

The `InputProducerHub`, authenticated input socket, supervised `zik-inputd`
process, exclusive physical evdev ownership, WM FIFO bridges and
keyboard/pointer/touch-to-ZDS dispatch paths are now implemented. The remaining
gates above are still required for a versioned WM event channel and full
live-socket/boot acceptance; host-side codec tests alone are not boot acceptance.

## Deliberate limitations

- The live WM still registers only its active framebuffer as display 0. ZDS now supports a second display record and primary migration/failover at the topology-service layer, but physical multi-monitor enumeration, hotplug detection, independent scanout and window migration between real outputs are not implemented.
- The WM currently supports one keyboard, one pointer and one touch source. Additional simultaneous devices and richer multitouch gestures are not yet implemented.
- The probe is an integration client, not a complete interactive desktop application. Full application runtime integration, adversarial fuzzing and broader process-exit/disconnect race coverage remain.
- QEMU boot and framebuffer checks pass, but physical hardware and broad GPU/display-driver coverage remain unverified.

## Validation

Host CI covers display-format/stride validation, primary-display selection, input-device lifecycle, surface registration, duplicate IDs, focus rollback, topmost pointer routing, key delivery, unregister behavior, bounded queue pressure, motion coalescing/order, critical-event preservation, per-client isolation, protocol framing, SO_PEERCRED authentication, capability ownership, generation-safe leases, pixel writes, disconnect cleanup and process-exit revocation.

Main-branch CI now builds the checkout's kernel, static userland, initramfs and ISO, then runs BIOS, UEFI and GUI QEMU smoke tests on each update. The current input-daemon integration is being validated through that pipeline; a skipped or failed build/smoke job is never counted as acceptance. Physical laptop boot testing remains the final hardware check.