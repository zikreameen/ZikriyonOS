# ZDS Process IPC Contract (Design Gate)

## Status

This document defines the requirements for moving ZDS from its current in-process
client event queues to independent application processes. It is a design contract,
not a claim that IPC is implemented. ZDS v1 has bounded header and request-payload encode/decode helpers with strict
validation. A kernel SO_PEERCRED authentication helper now maps only root-owned,
PID 1-managed child processes to server-derived client identities. A fixed-capacity
seven-session registry stores authenticated process generations, rejects duplicate
PID/client identities, and validates generation-tagged client handles. There is now a root-only AF_UNIX stream endpoint at `/tmp/zikriyon-zds.sock`. PID 1
launches a separate static `zds-probe` executable, and the endpoint validates
SO_PEERCRED, creates a bounded client session, performs HELLO negotiation, and
retires sessions on disconnect. Surface/event request dispatch is intentionally
not enabled yet.

The x86_64 Linux kernel configuration enables AF_UNIX (`CONFIG_UNIX=y`). Userland
now has wrappers for `fork`, `execve`, `wait4`, `listen`, `accept4`, and
`getsockopt` in addition to the existing socket calls. A fixed-capacity process
manager is wired into the no_std userland; it records only children it launches,
tracks app IDs and generations, validates static argv/envp vectors, and reaps each
managed PID explicitly. This is a process-lifecycle foundation, not yet an active
ZDS endpoint: no application executable is currently launched through it, and
kernel-reported SO_PEERCRED is now validated by a host-tested helper against the active child registry, but no listening IPC server calls it yet.
The apps tree remains UI specifications and READMEs rather than independent app
executables.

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

## Surface-dispatch decision gate

The private root-only HELLO endpoint is an identity/transport milestone, not a complete app API. Do not enable surface or event request dispatch until all of the following exist and are tested:

- Launch independent app executables through the managed fork/execve path and
  exercise child exit/reap behavior in the running system.
- [x] A root-only AF_UNIX stream listen/accept lifecycle; accepted sockets are
  non-blocking and close-on-exec.
- [x] SO_PEERCRED is checked immediately after accept4 against the active managed
  child registry; untrusted peers are closed before protocol decoding.
- [x] Fixed-capacity session slots and disconnect cleanup; the socket path is chmod 0600.
- A documented per-app permission/capability model for surface ownership and focus.
- A ZDM-owned shared-surface/pixel update bridge; no framebuffer or raw pointer crosses IPC.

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

1. [x] Add a fixed-capacity process registry and fork/execve/wait4 launcher foundation;
   wire it into the no_std userland. AF_UNIX is enabled in the pinned kernel config.
2. Launch actual independent app executables and validate process creation, exit, and
   reaping in the running system.
3. Implement the AF_UNIX listen/accept4 server and obtain SO_PEERCRED from each
   accepted connection; reject peers not present in the active managed-child registry.
5. [x] Implement strict message header and request-payload encode/decode with
   malformed-input and bounds tests. Complete-frame helpers are available in
   `shell/zds/protocol.rs`; these helpers do not open a transport or authenticate peers.
6. Bind authenticated transport peers to internal client slots; never accept caller-supplied IDs.
7. Add create/update/destroy/focus/event-read handlers and disconnect cleanup.
8. Add multi-client adversarial tests: spoofed IDs, stale generations, cross-client
   surface access, truncated/oversized messages, unknown opcodes, queue pressure,
   and disconnect during focus/event delivery.
9. Only after those checks pass, integrate real app executables and validate the
   ZDM/ZDS desktop lifecycle.

## Current implementation boundary

The v1 framing/payload codec, fixed-capacity process manager, inherited-FD closure,
static probe executable, SO_PEERCRED authenticator, bounded client sessions, and
non-blocking authenticated HELLO transport are implemented. Surface creation/update,
shared pixel transfer, focus, event-read dispatch, per-app capabilities, and live
runtime validation remain outstanding. The existing in-process `drain_client_events`
API is still not an independent app event channel.
It is not an app-process IPC interface and must not be described as one.
