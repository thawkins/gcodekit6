# Device Manager

Device Manager is where you create and maintain **device profiles** (your machine definitions) including connection info, travel limits, and capabilities.

A *device profile* is separate from the live machine connection: it’s a saved record that can be reused and shared.

## Left panel: devices list
- **Search** filters profiles by name/description.
- The active profile (the one chosen with **Set Active**) shows an **Active** badge.
- **Add Device** creates a new profile.

## Right panel: edit tabs
Device profiles are edited via four tabs: General, Connection, Dimensions, Capabilities.

### Action buttons
- **Save** - Saves changes to the device profile
- **Cancel** - Discards changes and closes the edit form
- **Delete** - Removes the device profile (with confirmation)
- **Sync from Device** - Updates device information from the currently connected device (only enabled when connected). This reads:
  - Maximum travel dimensions from $130, $131, $132 (X/Y/Z max travel)
  - Max spindle speed from $30
  - Laser mode capability from $32
  - Firmware version information
- **Set Active** - Makes this profile the default device

### Connection
Configure how to reach the controller:
- Connection type: Serial, TCP/IP or WebSocket
- Serial port and baud rate
- TCP host/port (TCP/IP and WebSocket)
- Connection timeout
- **Auto Reconnect**: when a connection drops, the app tries to reopen it up to 10 times, waiting 1 s, 2 s, then 5 s between attempts

### Dimensions (travel limits)
Set machine travel limits (X/Y/Z min/max). These are used across the app for:
- Visualizer bounds overlays
- Designer “fit to device” behaviors
- CAM sanity checks
- Machine Control's continuous-jog limit (max - min) and Machine Limits readout (min - max), until the controller reports $130-$132

### Capabilities
Enable features that affect UI and toolpaths:
- **Has Spindle** -> enables spindle power + max spindle speed fields
- **Has Laser** -> enables laser power fields
- Coolant support (if your controller/machine uses it)
- **Jogging** -> **Jog Step** and **Jog Feed Rate**: the step and feed Machine Control starts with for this machine (defaults 1 mm and 1000 mm/min). Values from the old Preferences > Machine page are copied once into the active profile, only where it still holds the defaults

## Workflow tips
- Keep one profile marked **Active** as your default machine.
- On the first start, and whenever the profiles file names no active profile when the app starts, one profile is made active (the new default profile on the first start, otherwise the first by name) and a **Choose a device profile** prompt asks which one is yours: **Set Active** makes the chosen profile active, **Open Device Manager** opens this page to create or edit one, and **Not now** keeps that one for this run. The prompt appears once per launch.
- Use descriptive names (e.g. “Shapeoko 4 XL (GRBL)” or “Laser Diode Rig”).
- If you change physical travel, update limits immediately to keep previews accurate.
- **Quick setup:** Connect to your device, create a new profile, then use **Sync from Device** to automatically populate dimensions and capabilities from the controller's $$ settings.

## Related
- [Device Config](help:device_config)
- [Machine Control](help:machine_control)
- [Visualizer](help:visualizer)
- [Index](help:index)


