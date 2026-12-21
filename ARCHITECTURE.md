# Architecture

| Module | Responsibility |
|---|---|
| `main.rs` | Startup, event handling, activation decision |
| `config.rs` | Defaults, file creation, parsing, validation |
| `idle.rs` | Wayland connection and ext-idle-notify-v1 v2 |
| `browser.rs` | Compositor detection, IPC queries, browser matching |
| `animation.rs` | Particle simulation and Cairo drawing |
| `overlay.rs` | Layer-shell windows, monitor hotplug, 16 ms timer |

## Threads

- **Wayland thread:** blocks on the event queue and sends events over a channel.
- **GTK main thread:** owns all UI and receives those events.
- **Worker pool:** runs compositor IPC, with a 5 second timeout per command.

## Activation

`Idled` starts a task that checks for protected fullscreen browsers every
`check_interval_seconds` until none is found, then shows the overlays and stops
querying. `Resumed` hides them. A generation counter cancels stale tasks, so a
slow query cannot show the screensaver after you return.

No timers run while you are active. The 16 ms timer exists only while the
screensaver is visible.
