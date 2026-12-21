# ArchIdle

A native, Wayland-only animated screensaver for Arch Linux and derivatives,
written in Rust. It shows floating particles on every monitor after a period
without keyboard or mouse input. It is **not** a screen locker.
It is designed to help prevent burn-in on OLED monitors.

The screensaver has a **Simplistic and Minimal Neural Design**.
It uses about 56 MB of RAM in testing. It is completely customisable through the config file, ranging from background color to the color of the dots and lines.
![archidle-animation.gif](https://github.com/user-attachments/assets/563337cd-c804-4eb8-91f8-37af6a63b481)

**Compositors:** Hyprland, Niri, Sway, River, Wayfire, KWin,
Labwc, Mango, Jay, Qtile. There is no X11 fallback.

## How it works

ArchIdle uses `ext-idle-notify-v1` **version 2** and
`get_input_idle_notification`, so idle inhibitors are ignored. It exits with an
error if the protocol, a seat, layer-shell or a supported compositor is missing.

## Setup by compositor

Follow **Install** and **systemd user service** below, then add your
compositor's lines so ArchIdle starts at login. All compositors use the same
build.

### Hyprland

`hyprland.lua`:

```lua
hl.on("hyprland.start", function()
  hl.exec_cmd("systemctl --user import-environment WAYLAND_DISPLAY HYPRLAND_INSTANCE_SIGNATURE && systemctl --user restart archidle")
end)
```

Older `hyprland.conf`:

```
exec-once = systemctl --user import-environment WAYLAND_DISPLAY HYPRLAND_INSTANCE_SIGNATURE && systemctl --user restart archidle
```

### Sway

`~/.config/sway/config`:

```
exec systemctl --user import-environment WAYLAND_DISPLAY SWAYSOCK && systemctl --user restart archidle
```

### Niri

No extra line is normally needed with `niri-session`.

### River (0.5 or newer)

`~/.config/river/init`:

```sh
export XDG_CURRENT_DESKTOP=river
systemctl --user import-environment WAYLAND_DISPLAY XDG_CURRENT_DESKTOP && systemctl --user restart archidle
```

### Wayfire

Needs `ext-idle-notify-v1` version 2, which older releases lack, and the
`autostart` and `foreign-toplevel` plugins. In `~/.config/wayfire.ini`, under
`[autostart]`:

```ini
archidle = env XDG_CURRENT_DESKTOP=wayfire sh -c 'systemctl --user import-environment WAYLAND_DISPLAY XDG_CURRENT_DESKTOP && systemctl --user restart archidle'
```

### Labwc

`~/.config/labwc/autostart`:

```sh
export XDG_CURRENT_DESKTOP=labwc
systemctl --user import-environment WAYLAND_DISPLAY XDG_CURRENT_DESKTOP && systemctl --user restart archidle
```

### Mango

`~/.config/mango/config.conf`:

```
exec-once=env XDG_CURRENT_DESKTOP=mango sh -c 'systemctl --user import-environment WAYLAND_DISPLAY XDG_CURRENT_DESKTOP && systemctl --user restart archidle'
```

### Jay

`~/.config/jay/config.toml`, as a top-level line above any `[section]`. If you
already have `on-graphics-initialized`, add this action to it instead.

```toml
on-graphics-initialized = { type = "exec", exec = { shell = "XDG_CURRENT_DESKTOP=jay; export XDG_CURRENT_DESKTOP; systemctl --user import-environment WAYLAND_DISPLAY XDG_CURRENT_DESKTOP && systemctl --user restart archidle" } }
```

### Qtile (Wayland)

`~/.config/qtile/config.py`:

```python
import subprocess
from libqtile import hook

@hook.subscribe.startup_once
def start_archidle():
    subprocess.Popen(
        "XDG_CURRENT_DESKTOP=qtile; export XDG_CURRENT_DESKTOP; "
        "systemctl --user import-environment WAYLAND_DISPLAY XDG_CURRENT_DESKTOP && systemctl --user restart archidle",
        shell=True,
    )
```

### KWin (KDE Plasma 6.7 or newer)

No extra line is needed. **Browser protection does not work on KWin**, so the
screensaver can appear over fullscreen video.

### Not supported: Mutter (GNOME) and Muffin (Cinnamon)

Neither offers `ext-idle-notify-v1`, which ArchIdle requires.

## Install

```sh
sudo pacman -S --needed base-devel rust gtk4 gtk4-layer-shell cairo wayland
cargo build --release
install -Dm755 target/release/archidle ~/.local/bin/archidle
```

## Manual Start

Run ArchIdle from a terminal inside your compositor session:

```sh
~/.local/bin/archidle
```

Press Ctrl+C to stop it.

## Configuration

`~/.config/archidle/config.toml` (or under `$XDG_CONFIG_HOME`) is created on
first launch. See [config/config.toml](config/config.toml) for every option.
Set `idle.timeout_minutes` for the timeout (default 30), and use
`[browser_protection]` to choose which fullscreen browsers block activation.
Restart ArchIdle after editing.

## systemd user service

```sh
install -Dm644 systemd/archidle.service ~/.config/systemd/user/archidle.service
systemctl --user daemon-reload
systemctl --user enable --now archidle
systemctl --user status archidle
journalctl --user -u archidle -f
systemctl --user disable --now archidle
```

## Limitations

- **systemd is required for the included autostart setup.** It will not work on
  non-systemd distributions such as Artix. ArchIdle itself does not depend on
  systemd and should run when started from your compositor config (untested).
- **Niri:** if the IPC output has no `is_fullscreen` field, ArchIdle treats a
  browser window as large as its output as fullscreen. A maximized window that
  fills the whole output also matches. If neither method is possible, the
  screensaver stays off and an error is logged.
- If a compositor query fails, the screensaver does not activate.
- Browsers installed as web apps may use other app IDs and are not matched.
- Find a window's ID with `hyprctl clients`, `niri msg windows` or
  `swaymsg -t get_tree`.

## License

MIT
