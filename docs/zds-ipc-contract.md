# ZDS Process IPC Contract

## Current status

ZDS now provides an authenticated, bounded AF_UNIX application-surface IPC path. It is beyond the initial HELLO-only milestone, but it is not yet a production-complete application runtime.

Implemented:
- Strict, bounded ZDS v1 framing, request codecs, response codecs, and malformed-input checks.
- Fixed-capacity process registry with fork/execve/wait4 launch and reap primitives.
- Child launch closes inherited descriptors 3+ before execve, preserving standard streams.
- A separate static zds-probe ELF is built, staged in the initramfs, and launched by PID 1; it exercises HELLO, server-issued surface creation, bounded BGRA32 pixel upload, focus, event-read, and surface destruction.
- A root-only AF_UNIX stream endpoint at /tmp/zikriyon-zds.sock, mode 0600.
- Non-blocking listen/accept4, kernel SO_PEERCRED validation against PID 1's managed-child registry, and bounded seven-client sessions.
- Authenticated SURFACE_CREATE, SURFACE_UPDATE, SURFACE_DESTROY, FOCUS_REQUEST, SURFACE_PIXELS, and capability-checked EVENT_READ dispatch after HELLO.
- Generation-bound app-only ZDM slot leases, server-generated opaque handles, bounded pixel copies into ZDM-owned buffers, and disconnect cleanup.
- Host tests cover peer authentication, ownership, stale generations, process-generation wraparound, slot exhaustion, event routing, compositor ordering, bridge lifecycle, fragmented stream frames, independent clients, malformed-frame isolation, per-client disconnect cleanup, and exact-generation process-exit revocation.

Still incomplete:
- The automatically launched static ZDS probe now exercises the complete protocol-level surface lifecycle, but its execution during a real boot has not yet been verified.
- Host tests cover concurrent clients and malformed-frame isolation; broader adversarial fuzzing and disconnect/process-exit race coverage remain necessary.
- Interactive app rendering/input, process exit/reaping under real runtime load, and compositor performance have not yet been verified.
- Kernel/ISO and BIOS/UEFI/GUI smoke builds remain paused until ZDM + ZDS development is complete.

## Security rules

1. Never trust a client ID, PID, UID, or surface owner supplied in a protocol payload.
2. Obtain identity only from kernel-provided AF_UNIX SO_PEERCRED on the accepted socket.
3. Accept only processes present in PID 1's active child registry. Current policy additionally requires UID 0 and GID 0.
4. Derive the ZDS client ID from the process-manager generation; clients cannot select or reuse it.
5. Bind every surface handle to one authenticated client and validate ownership on every operation.
6. Validate protocol version, exact frame length, opcode, flags, reserved bytes, and geometry before changing state.
7. No framebuffer pointer, user pointer, or ZDM pixel-buffer address crosses IPC. ZDM remains the only owner of pixel storage and composition.
8. Keep client slots, frame buffers, event queues, and pending responses fixed-capacity. Reject overflow without corrupting another client's state.
9. On disconnect or process exit, revoke focus, retire all owned handles by generation, and discard that client's pending events.

## Transport and permission model

- Socket path: /tmp/zikriyon-zds.sock.
- Socket mode: 0600; current clients are root-owned children launched by PID 1.
- Listener and accepted descriptors are non-blocking and close-on-exec.
- SO_PEERCRED is read immediately after accept4, before any request is decoded.
- The session registry has seven fixed slots. Duplicate PID/client identities and stale generations are rejected.
- The live server dispatches HELLO, surface create/update/destroy, focus, bounded pixel writes, and capability-checked per-client EVENT_READ.
- The fixed-capacity capability registry binds logical surface IDs and compositor slots to authenticated client/app/process generations. Grants carry both capability and allocator generations.
- Live AF_UNIX dispatch now handles create/update/destroy/focus/pixel writes and capability-checked event reads. No raw pointer or framebuffer descriptor crosses IPC.
- Disconnect and managed-process-exit cleanup retire exact leases, unregister surfaces, and discard only the retired client's queued events. PID 1 force-closes a session by exact PID plus process generation after wait4, even if a descendant kept an inherited socket descriptor open.
- Host validation now includes multi-client socket framing, malformed-frame isolation, bounded event queues, generation-bound handles, disconnect cleanup, and forced session revocation after managed process exit (including PID reuse protection). Remaining work is broader adversarial/fuzz testing plus boot/runtime verification of the standalone app surface probe, interactive input, process exit/reaping, and compositor performance.

## Version 1 wire model

All messages use explicit little-endian serialization. Rust struct memory layouts are never sent directly.

| Field | Width | Rule |
| --- | ---: | --- |
| magic | 4 bytes | ZDS1 |
| version | 2 bytes | Exact supported version |
| opcode | 2 bytes | Enumerated request/response |
| message_len | 4 bytes | Header plus payload; bounded to 256 bytes |
| request_id | 4 bytes | Correlates response |
| flags | 4 bytes | Must be zero |

Defined request opcodes:
- HELLO
- SURFACE_CREATE
- SURFACE_UPDATE
- SURFACE_DESTROY
- FOCUS_REQUEST
- EVENT_READ
- RESPONSE

The live endpoint dispatches HELLO, surface create/update/destroy, focus requests, bounded pixel writes, and EVENT_READ through the authenticated bridge. Event responses contain a status, a count, and up to eight fixed-size 24-byte event records.

## Implementation sequence

1. [x] Add fixed-capacity process registry and fork/execve/wait4 wrappers.
2. [x] Close inherited privileged descriptors before executing a child app.
3. [x] Build and stage a separate static zds-probe executable; PID 1 launches and reaps it.
4. [x] Add strict ZDS v1 framing/payload codecs and malformed-input tests.
5. [x] Add SO_PEERCRED extraction, managed-child authentication, generation-tagged session registry, and host tests.
6. [x] Add root-only non-blocking AF_UNIX HELLO server with bounded clients and disconnect cleanup.
7. [x] Add ZDM-owned app-surface buffers, generation-bound leases, bounded pixel writes, and per-app capabilities.
8. [x] Implement authenticated surface create/update/destroy, focus, pixel-write, and event-read dispatch.
9. [x] Add socket-level fragmented-frame, independent multi-client, malformed-frame isolation, and disconnect cleanup tests; existing host suites cover queue pressure and generation-bound teardown.
10. [ ] Run the static app surface lifecycle probe during BIOS/UEFI/GUI boot smoke, verify app pixels/input/events and process reaping, then measure compositor performance.

## Boundary

The in-process drain_client_events API remains host-testable, and the AF_UNIX EVENT_READ operation now exposes bounded per-client event batches to authenticated apps. ZDS still needs adversarial multi-client testing and runtime boot/process-lifecycle validation.


## ZDM app-slot allocation milestone

ZDM now separates its fixed slot table into two disjoint ranges:

- Slots 0-6 remain reserved for the legacy window manager.
- Slots 7-13 are reserved for authenticated ZDS app surfaces.

The server-side allocator issues a generation-tagged lease bound to a nonzero
client ID and process generation. Applications do not choose slot numbers.
Release requires the exact lease; stale or cross-client leases cannot retire a
new owner's slot. Retiring a lease zeroes any existing ZDM pixel buffer and
hides the surface before the slot becomes reusable.

The compositor now replays all visible WM and app surfaces in one global
z-order, with stable slot-order tie breaking. The WM and app slot ranges remain
disjoint for ownership, but their windows can be raised and interleaved in the
same stack. Desktop overlays and the dock are composed above the window stack.
App surfaces can be configured and updated only through a generation-bound
lease; `write_app_pixels` verifies exact lease ownership before bounded copies
into tightly packed BGRA32 ZDM-owned storage.

The ZDS fixed-capacity registry now covers all 14 compositor slots, matching the
seven legacy WM slots plus seven app slots. Capability grants are restricted to
the app-only range (7-13) and retain the exact ZDM lease generation for safe
retirement. Disconnect cleanup now releases only that exact lease, so an old
grant cannot clear a slot already reassigned to another process generation. It
also discards queued events for the disconnected client while preserving other
clients' pending event order.
Both ZDM and ZDS reject overflowing surface coordinates; ZDM also rejects
visible app surfaces whose origin is outside the display while allowing safe
right/bottom edge clipping. Pointer routing tests cover the expanded app range.

The `ZdsAppSurfaceBridge` connects authenticated server-side identity, opaque
surface IDs, app-only ZDM leases, ZDS logical surfaces, capability checks,
bounded pixel writes, focus, update, destroy, and disconnect cleanup. The live
AF_UNIX dispatcher now invokes it for SURFACE_CREATE, SURFACE_UPDATE,
SURFACE_DESTROY, FOCUS_REQUEST, and SURFACE_PIXELS after HELLO. Create responses
return a server-generated opaque surface handle. Host tests exercise bridge
ownership, stale-lease reuse, slot exhaustion, focus, pixel writes, and per-client
teardown; transport tests verify handle-bearing responses. EVENT_READ is now supported with a bounded per-client response batch; the client
receives at most eight fixed-size event records per request. Legacy WM input and
surface synchronization stay on the internal WM path and do not consume app event
queue capacity. The first surface granted to a client receives a bounded snapshot
of currently connected displays and input devices; subsequent changes are
broadcast once per authenticated app client. The fixed event queue
coalesces stale pointer motion for the same surface, caps each client at eight
queued events, and evicts motion before rejecting critical key/button/lifecycle
events; drop and coalescing counters are exposed for diagnostics.


## Response payloads

Every response begins with a 16-bit status code. A successful SURFACE_CREATE
response appends a 32-bit server-generated opaque surface handle. EVENT_READ
responses append a 16-bit event count followed by up to eight 24-byte records:
kind (1), display ID (1), code (2), value (4), x (4), y (4), sequence (4),
and surface ID (4). All multi-byte fields are little-endian. Clients can use
the protocol response decoders to validate handle and event-batch lengths.


Response status values are: `0` success, `1` unsupported operation/format,
`2` protocol-state error, `3` ownership or capability denied, `4` invalid
identity/geometry/payload, and `5` unavailable surface or exhausted resources.


App surface pixel storage is tightly packed BGRA32 with no WM shadow padding.
For a create/update geometry of width `w` and height `h`, the app buffer is
`w * h * 4` bytes and the row stride is `w * 4` bytes. SURFACE_PIXELS offsets
are byte offsets from the start of that buffer; the server bounds-checks every
write before copying into ZDM-owned storage.


## Static userland lifecycle probe

The `zds-probe` executable is a freestanding x86_64 static ELF with no libc dependency. After PID 1 starts the protected ZDS socket, it authenticates with HELLO, creates three overlapping 64×40 BGRA32 surfaces, uploads pixels in bounded protocol frames, focuses the top surface, waits for a real keyboard-press event targeted at that surface, and destroys all three server-issued handles. It validates response framing, request correlation, status, reserved fields, and event-batch size before continuing. Its success line is printed only after the destroy response is accepted.

This is a protocol/runtime integration probe, not a production desktop application. CI runs the static ELF against a strict local AF_UNIX fixture that verifies every request, handle, pixel offset, payload byte, event response, and destroy operation. BIOS GUI smoke samples the expected RGB pixels from all three overlapping surfaces to verify ZDM z-order and framebuffer output, then checks the recorded frame used bounded partial damage rather than a full-screen redraw before injecting a key through the QEMU monitor. BIOS and UEFI GUI smoke require PID 1 to report a zero probe exit code. These boot checks run only on the ZDM/ZDS integration branch.


Process-generation allocation skips any nonzero generation still held by a live process record, including across counter wraparound. PID 1 reaps child exits before polling new ZDS requests in each WM loop iteration, then force-retires the exact PID/generation session so inherited socket descriptors cannot outlive the registered process identity.
