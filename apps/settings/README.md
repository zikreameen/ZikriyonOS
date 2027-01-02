# Zikriyon Settings

Zikriyon Settings is a standalone first-party userland application. It presents
its own Zikriyon Display Server (ZDS) surface and submits drawing through
authenticated ZDS IPC. It does not access the framebuffer directly.

## Current implementation

- Launchable as `/usr/bin/zik-settings` from the desktop launcher.
- Creates, focuses, updates and destroys its own ZDS surface.
- Displays an initial static system-preferences screen.
- Supports Escape to close the app.
- Uses a fixed initial 480×320 surface.

## Not implemented yet

Settings controls are currently visual placeholders. Appearance changes, display
configuration, input preferences, sound settings, network settings, persistence,
and applying changes to system services are not implemented. The current app is
an integration prototype, not a functional settings manager.

## UI direction

See [UI-SPEC.md](UI-SPEC.md) for the intended Paper Glass navigation rail and
settings pane. The specification describes the target design; it should not be
read as a claim that all of those controls already work.

## Architecture boundary

Settings state and persistence belong to this app and its settings services.
Window composition, input routing and presentation are provided by shell services.
No direct framebuffer imports or `/dev/fb0` access are permitted.
