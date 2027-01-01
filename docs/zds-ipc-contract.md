# ZDS Process IPC Contract

## Current status

ZDS provides an authenticated, bounded AF_UNIX application-surface IPC path. It is beyond the HELLO-only milestone, but it is not yet a production-complete application runtime.

Implemented:
- Strict, bounded ZDS v1 framing, request codecs, response codecs and malformed-input checks.
- Fixed-capacity process registry with fork/execve/wait4 launch and reap primitives.
- Reserved process identity `PROCESS_APP_ID_INPUT_SERVICE` for the future standalone physical input service. This identity is deliberately denied by the ordinary app-surface authentication endpoint.
- Child launch closes inherited descriptors 3+ before execve while preserving standard streams.
- A separate static zds-probe ELF is built, staged in the initramfs and launched by PID 1.
- A root-only AF_UNIX stream endpoint at /tmp/zikriyon-zds.sock, mode 0600.
- Non-blocking listen/accept4, close-on-exec descriptors, kernel SO_PEERCRED validation and bounded client sessions.
- Authenticated SURFACE_CREATE, SURFACE_UPDATE, SURFACE_DESTROY, FOCUS_REQUEST, SURFACE_PIXELS and capability-checked EVENT_READ dispatch after HELLO.
- Generation-bound app-only ZDM slot leases, server-generated opaque handles, bounded pixel copies into ZDM-owned buffers and disconnect cleanup.
- Host tests for peer authentication, ownership, stale generations, process-generation wraparound, slot exhaustion, event routing, compositor ordering, bridge lifecycle, fragmented stream frames, independent clients, malformed-frame isolation, per-client disconnect cleanup and exact-generation process-exit revocation.
- BIOS and UEFI GUI QEMU smoke tests execute the static probe during boot. The probe creates three overlapping surfaces, uploads pixels, requests focus, receives a keyboard event and destroys its surfaces. The smoke workflow validates expected framebuffer colors and requires a successful probe exit.

Still incomplete:
- The probe is an integration test client, not a full interactive desktop application or app SDK.
- Multi-monitor hotplug and display migration are not implemented.
- A bounded ZIN1 v1 wire codec now defines source-connect, source-disconnect and normalized-event frames with strict lengths, generations, device kinds, timestamps and reserved-byte validation. Host tests cover valid round trips and malformed frames. This is a codec contract only, not a live socket or running daemon.
- `zik-inputd` is not yet an executable service: the WM still owns evdev discovery, file descriptors and reads. The input-service process identity is reserved, a dedicated peer-role authenticator now accepts only that identity, and the app endpoint rejects it. The ZIN1 event wire codec exists, but the dedicated producer socket, kernel peer-role validation on that socket, PID 1 launch/restart and WM ownership migration remain to be implemented.
- Broader adversarial protocol fuzzing and additional disconnect/process-exit race coverage remain necessary.
- Interactive rendering/input across multiple real applications and sustained runtime load need validation beyond the probe.
- Physical hardware coverage and repeatable compositor performance benchmarks remain outstanding.

## Security rules

1. Never trust a client ID, PID, UID or surface owner supplied in a protocol payload.
2. Obtain peer identity only from kernel-provided AF_UNIX SO_PEERCRED on the accepted socket.
3. Accept only processes present in PID 1's active child registry. Current policy additionally requires UID 0 and GID 0.
4. Derive the ZDS client identity from the process-manager generation; clients cannot select or reuse it.
5. Bind every surface handle to one authenticated client/app/process generation and validate ownership on every operation.
6. Validate protocol version, exact frame length, opcode, flags, reserved bytes and geometry before changing state.
7. No framebuffer pointer, user pointer or ZDM pixel-buffer address crosses IPC. ZDM remains the only owner of pixel storage and composition.
8. Keep client slots, frame buffers, event queues and pending responses fixed-capacity. Reject overflow without corrupting another client's state.
9. On disconnect or process exit, revoke focus, retire all owned handles by generation and discard that client's pending events.

## Transport and permission model

- Socket path: /tmp/zikriyon-zds.sock.
- Socket mode: 0600; current clients are root-owned children launched by PID 1.
- Listener and accepted descriptors are non-blocking and close-on-exec.
- SO_PEERCRED is read immediately after accept4, before any request is decoded.
- The session registry has seven fixed slots. Duplicate PID/client identities and stale generations are rejected.
- The live server dispatches HELLO, surface create/update/destroy, focus, bounded pixel writes and capability-checked per-client EVENT_READ.
- The fixed-capacity capability registry binds logical surface IDs and compositor slots to authenticated process generations. Grants carry both capability and allocator generations.
- Disconnect and managed-process-exit cleanup retire exact leases, unregister surfaces, clear pixel storage and discard only the retired client's queued events. PID 1 force-closes a session by exact PID plus process generation after wait4, even if an inherited socket descriptor remains open.
- Host validation includes multi-client socket framing, malformed-frame isolation, bounded event queues, generation-bound handles, disconnect cleanup and forced session revocation after managed process exit, including PID reuse protection.

## ZIN1 input-producer wire model

ZIN1 is a separate, fixed-size codec contract for the future input-service producer channel. It is not multiplexed into the app-surface socket. Frames use a 12-byte header (`ZIN1`, version, opcode, exact frame length). Source lifecycle frames are 20 bytes; normalized input event frames are 40 bytes. Source ID, device kind, nonzero source generation, timestamps and reserved bytes are validated. The codec performs no socket I/O and does not itself authenticate a sender. A dedicated endpoint must authenticate the PID 1-managed input-service process role before accepting any ZIN1 frame. A separate `authenticate_input_service_peer` policy helper now verifies root credentials, active PID 1 process registration and the reserved input-service app identity; the ordinary app authenticator continues to reject that role. The dedicated socket and frame dispatch are still pending.

Defined ZIN1 opcodes: `SOURCE_CONNECTED`, `SOURCE_DISCONNECTED`, and `INPUT_EVENT`.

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
- SURFACE_PIXELS

The live endpoint dispatches the operations above through the authenticated bridge. Event responses contain a status, a count and up to eight fixed-size 24-byte event records.

## Implementation sequence

1. [x] Add fixed-capacity process registry and fork/execve/wait4 wrappers.
2. [x] Close inherited privileged descriptors before executing a child app.
3. [x] Build and stage a separate static zds-probe executable; PID 1 launches and reaps it.
4. [x] Add strict ZDS v1 framing/payload codecs and malformed-input tests.
5. [x] Add SO_PEERCRED extraction, managed-child authentication, generation-tagged session registry and host tests.
6. [x] Add root-only non-blocking AF_UNIX HELLO server with bounded clients and disconnect cleanup.
7. [x] Add ZDM-owned app-surface buffers, generation-bound leases, bounded pixel writes and per-app capabilities.
8. [x] Implement authenticated surface create/update/destroy, focus, pixel-write and event-read dispatch.
9. [x] Add socket-level fragmented-frame, multi-client and malformed-frame isolation tests.
10. [x] Exercise the static client lifecycle in the BIOS/UEFI GUI QEMU smoke workflow.
11. [ ] Complete an interactive app runtime and SDK on top of this transport.
12. [ ] Expand adversarial fuzzing and physical hardware/runtime validation.
13. [x] Define the bounded ZIN1 source lifecycle and normalized event wire codec with malformed-frame tests.
14. [ ] Implement `zik-inputd` as a PID 1-managed process with a dedicated authenticated input-producer transport; move evdev discovery/read ownership out of the WM only after end-to-end producer delivery and disconnect tests pass.