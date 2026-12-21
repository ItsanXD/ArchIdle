# ArchIdle

A native, Wayland-only animated screensaver for Arch Linux and derivatives,
written in Rust. It shows floating particles on every monitor after a period
without keyboard or mouse input. It is **not** a screen locker.

The screensaver has a **Simplistic and Minimal Neural Design**.
It uses about 56 MB of RAM in testing. It is completely customisable through the config file, ranging from background color to the color of the dots and lines.
![archidle-animation.gif](https://github.com/user-attachments/assets/563337cd-c804-4eb8-91f8-37af6a63b481)

**Compositors:** Hyprland, Niri, Sway. There is no X11 fallback.

## How it works

ArchIdle uses `ext-idle-notify-v1` **version 2** and
`get_input_idle_notification`, so idle inhibitors are ignored. It exits with an
error if the protocol, a seat, layer-shell or a supported compositor is missing.

## Hyprland and Sway: add this line first

These compositors do not always start the user service on their own. Add your
line to the compositor config, then follow the install steps below. It takes
effect at your next login.

**Hyprland** (`hyprland.conf` syntax):

```sh
exec-once = systemctl --user import-environment WAYLAND_DISPLAY HYPRLAND_INSTANCE_SIGNATURE && systemctl --user restart archidle
```

**Sway** (`~/.config/sway/config`):

```sh
exec systemctl --user import-environment WAYLAND_DISPLAY SWAYSOCK && systemctl --user restart archidle
```

Niri started through `niri-session` normally needs no extra line.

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
