# ZDS Process IPC Contract (Design Gate)

## Status

This document defines the requirements for moving ZDS from its current in-process
client event queues to independent application processes. It is a design contract,
not a claim that IPC is implemented. ZDS v1 now has bounded header and request-payload
encode/decode helpers with strict validation; there is still no transport, peer
authentication, request dispatcher, or independent application process model.

The current userland has raw x86_64 wrappers for `socket`, `bind`, `connect`,
`sendto`, and `recvfrom`, but it does not expose a complete server lifecycle
(`listen`/`accept`) or a ZikriyonOS process identity/credential API. The current
apps tree is also specifications and READMEs, not independently launched app
executables. These are prerequisites, not details to paper over.

## Non-negotiable security rules

1. **Never trust a client ID in a message.** The server must obtain the caller's
   process identity from a kernel-controlled peer-credential mechanism or an
   equivalent capability passed by a trusted process manager.
2. A client may operate only on surfaces registered to its authenticated identity.
   A caller-supplied PID, client ID, or surface owner field is never authentication.
3. Surface IDs must be allocated or authorized by ZDS. IDs must not be reusable
   across clients while stale handles can still exist; use generation-tagged handles.
4. Validate protocol version, message length, opcode, flags, reserved bytes,
   surface ownership, and all geometry before changing server state.
5. No user pointer, framebuffer pointer, or ZDM pixel-buffer address crosses IPC.
   ZDM remains the only owner of pixel storage and composition.
6. All queues, message buffers, client slots, and pending requests remain bounded.
   Queue exhaustion returns an explicit error and must not corrupt another client's
   events or silently discard key/button/lifecycle transitions.
7. A disconnected or terminated client must have its surfaces unregistered, focus
   revoked, and pending events discarded or retired by generation.

## Transport decision gate

Do not expose a public socket endpoint until all of the following exist and are tested:

- A real independent app process launch/lifecycle model.
- A server-side endpoint lifecycle supported by the kernel interface (for example,
  a complete local stream-socket listen/accept path, or a trusted socket-activation
  design).
- Kernel-authenticated peer identity or an equivalent unforgeable capability.
- Close/disconnect detection and deterministic client cleanup.
- A documented permission model limiting access to the ZDS endpoint.

The current raw syscall wrappers alone do not satisfy these requirements. In
particular, adding `listen` and `accept` wrappers would provide transport mechanics,
not peer authentication or a process model.

## Version 1 message model

Use a fixed-size, explicitly serialized header. Do not transmit Rust struct memory
layouts directly.

| Field | Width | Rule |
| --- | ---: | --- |
| magic | 4 bytes | Fixed ZDS protocol marker |
| version | 2 bytes | Exact supported major version |
| opcode | 2 bytes | Enumerated request/response operation |
| message_len | 4 bytes | Header plus payload; bounded by server maximum |
| request_id | 4 bytes | Correlates response with request |
| flags | 4 bytes | Must be zero until defined |

The first protocol revision should support only:

- HELLO: negotiate protocol version; identity comes from the transport, not payload.
- SURFACE_CREATE: request a logical surface; server assigns the surface handle.
- SURFACE_UPDATE: update bounded geometry/visibility metadata for an owned handle.
- SURFACE_DESTROY: destroy an owned handle and revoke associated focus.
- FOCUS_REQUEST: request focus; ZDS applies policy and returns the result.
- EVENT_READ: drain a bounded number of events for the authenticated client.
- RESPONSE: explicit status plus operation-specific bounded payload.

Do not include arbitrary memory sharing, framebuffer access, direct drawing, or
client-selected ownership in version 1.

## Ownership and event semantics

- The authenticated transport identity maps to an internal ZDS client slot.
- A successful SURFACE_CREATE binds the generated surface handle to that slot.
- Pointer targeting remains based on ZDS's registered visible surfaces and z-order.
- Key events are delivered only to the currently focused, still-connected owner.
- EVENT_READ removes only events belonging to the authenticated client and preserves
  the relative order of events for every other client.
- Pointer-motion coalescing may remain; key, button, focus, and lifecycle transitions
  must retain the existing critical-event preservation policy.
- Client disconnect invalidates all handles by generation, emits lifecycle/focus
  changes to the remaining interested clients, and cannot free another client's slot.

## Implementation sequence

1. Add a kernel-backed process identity and lifecycle contract, or document the
   trusted capability supplied by the process manager.
2. Establish independent app process creation and termination notification.
3. Select and implement the authenticated local transport; add syscall wrappers only
   when the kernel supports the corresponding operation.
4. [x] Implement strict message header and request-payload encode/decode with
   malformed-input and bounds tests. Complete-frame helpers are available in
   `shell/zds/protocol.rs`; these helpers do not open a transport or authenticate peers.
5. Bind transport peers to internal client slots; never accept caller-supplied IDs.
6. Add create/update/destroy/focus/event-read handlers and disconnect cleanup.
7. Add multi-client adversarial tests: spoofed IDs, stale generations, cross-client
   surface access, truncated/oversized messages, unknown opcodes, queue pressure,
   and disconnect during focus/event delivery.
8. Only after those checks pass, integrate real app executables and validate the
   ZDM/ZDS desktop lifecycle.

## Current implementation boundary

The v1 framing and payload codec are implemented and host-tested. Until the
transport, process identity, independent process lifecycle, and disconnect cleanup
prerequisites above are satisfied, the existing in-process `drain_client_events` API
remains a host-testable coordination API only. It is not an app-process IPC interface
and must not be described as one.
