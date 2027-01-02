# Zikriyon Files

Zikriyon Files is a standalone first-party userland application. Its window is a
Zikriyon Display Server (ZDS) surface; drawing is submitted over the ZDS IPC
protocol and the app does not access the framebuffer directly.

## Current implementation

- Launchable as `/usr/bin/zik-files` from the desktop launcher.
- Creates, focuses, updates and destroys its own ZDS surface.
- Reads a bounded listing of `/home` using `openat` and `getdents64`.
- Displays the first six available directory entries.
- Supports Escape to close the app.
- Uses a fixed initial 480×320 surface.

## Not implemented yet

Directory navigation, opening files, sorting, selection, copy/move/rename/delete,
mount discovery, per-pane state and persistent view preferences are not implemented.
The current app is an integration prototype, not a complete file manager.

## UI direction

See [UI-SPEC.md](UI-SPEC.md) for the intended Paper Glass two-pane file manager.
The specification describes the target design; it should not be read as a claim
that all of those interactions already exist.

## Architecture boundary

Filesystem view state and file operations belong to this app. Window composition,
input routing and presentation are provided by shell services. No direct framebuffer
imports or `/dev/fb0` access are permitted.
