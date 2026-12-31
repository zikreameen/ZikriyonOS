# ZDS Process IPC Contract

## Current status

ZDS has a limited, authenticated AF_UNIX HELLO transport. This is a real process-to-process handshake, not a complete application IPC API.

Implemented:
- Strict, bounded ZDS v1 header and request-payload codecs.
- Fixed-capacity process registry and fork/execve/wait4 lifecycle foundation.
- Child launch closes inherited descriptors 3+ before execve, preserving only standard streams.
- A separate static zds-probe ELF is built, copied into the initramfs, and launched by PID 1 when the desktop starts.
- A root-only AF_UNIX stream endpoint at /tmp/zikriyon-zds.sock, mode 0600.
- Non-blocking listen/accept4, kernel SO_PEERCRED validation against PID 1's managed-child registry, bounded seven-client sessions, HELLO request/response, and disconnect cleanup.
- Host tests cover spoofed/unmanaged PIDs, non-root credentials, duplicate sessions, stale generations, and capacity.

The endpoint currently accepts HELLO only. Surface create/update/destroy, focus, event-read, shared pixel transport, and app capability enforcement are not enabled. Other opcodes receive an explicit unsupported status. Runtime boot/exit behavior has not been verified because kernel/ISO and GUI smoke builds remain paused.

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
- A fixed-capacity ZDS capability registry now binds logical surface IDs and compositor slots to authenticated client/app/process generations. Grants support least-privilege create/update/destroy/focus/event-read operations and generation-scoped revocation. Disconnect cleanup extracts only grants for the retired client/process generation, unregisters their logical ZDS surfaces, releases the exact generation-tagged ZDM app-slot lease, zeroing and hiding its buffer before that slot can be reused. Capability grants now retain the allocator generation as well as their own grant generation. The registry is still not wired into live surface IPC dispatch.

Do not enable surface/event dispatch until the following are implemented and tested:
- A ZDM-owned surface buffer bridge with bounded pixel updates. No raw pointer or framebuffer descriptor is passed to an app.
- Wire the generation-bound capability registry into create/update/destroy/focus/event-read dispatch, with server-derived surface IDs and slot assignment.
- Request/response dispatch for all enabled opcodes, including event serialization and per-client delivery.
- Deterministic disconnect/process-exit cleanup of surfaces, focus, and queued events.
- Multi-client adversarial tests for cross-client handle access, spoofing, stale generations, malformed frames, queue pressure, and disconnect races.
- Runtime verification of independent app creation, HELLO, event delivery, exit, and reaping.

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

The live endpoint dispatches HELLO, surface create/update/destroy, focus requests, bounded pixel writes, and EVENT_READ through the authenticated bridge. Event responses contain a status, a count, and up to nine fixed-size 24-byte event records.

## Implementation sequence

1. [x] Add fixed-capacity process registry and fork/execve/wait4 wrappers.
2. [x] Close inherited privileged descriptors before executing a child app.
3. [x] Build and stage a separate static zds-probe executable; PID 1 launches and reaps it.
4. [x] Add strict ZDS v1 framing/payload codecs and malformed-input tests.
5. [x] Add SO_PEERCRED extraction, managed-child authentication, generation-tagged session registry, and host tests.
6. [x] Add root-only non-blocking AF_UNIX HELLO server with bounded clients and disconnect cleanup.
7. [ ] Add ZDM-owned shared-surface/pixel update bridge and per-app capabilities.
8. [ ] Implement surface create/update/destroy, focus, and event-read dispatch.
9. [ ] Add multi-client adversarial and disconnect-race tests.
10. [ ] Re-enable final kernel/ISO builds only after ZDM and ZDS development is complete; validate BIOS/UEFI/GUI and runtime process lifecycle.

## Boundary

The current in-process drain_client_events API remains a host-testable coordination API. It is not yet an independent app event channel. ZDS is not complete until surface/event dispatch, ZDM integration, app lifecycle cleanup, and runtime validation are finished.


## ZDM app-slot allocation milestone

ZDM now separates its fixed slot table into two disjoint ranges:

- Slots 0-6 remain reserved for the legacy window manager.
- Slots 7-13 are reserved for authenticated ZDS app surfaces.

The server-side allocator issues a generation-tagged lease bound to a nonzero
client ID and process generation. Applications do not choose slot numbers.
Release requires the exact lease; stale or cross-client leases cannot retire a
new owner's slot. Retiring a lease zeroes any existing ZDM pixel buffer and
hides the surface before the slot becomes reusable.

The compositor now also replays visible, allocated app slots after the seven
legacy WM windows and before desktop overlays/dock. App slots are ordered by
their server-assigned z-index with stable slot-order tie breaking. This is an
initial separate app layer, not yet a unified z-order interleaved with WM
windows. App surfaces can be configured and updated only through a generation-bound
lease; `write_app_pixels` verifies exact lease ownership before bounded copies
into ZDM-owned storage.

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
receives at most nine fixed-size event records per request.


## Response payloads

Every response begins with a 16-bit status code. A successful SURFACE_CREATE
response appends a 32-bit server-generated opaque surface handle. EVENT_READ
responses append a 16-bit event count followed by up to nine 24-byte records:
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
