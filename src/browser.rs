//! Compositor detection and fullscreen browser inspection.

use crate::config::BrowserProtection;
use anyhow::{bail, Context, Result};
use serde_json::Value;
use std::process::Command;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Compositor {
    Hyprland,
    Niri,
    Sway,
    River,
    Wayfire,
    KWin,
    Labwc,
    Mango,
    Jay,
    Qtile,
}

impl Compositor {
    pub fn detect() -> Result<Self> {
        let set = |name: &str| std::env::var_os(name).is_some_and(|v| !v.is_empty());
        let desktop = std::env::var("XDG_CURRENT_DESKTOP")
            .unwrap_or_default()
            .to_lowercase();
        let is = |name: &str| desktop.split(':').any(|d| d == name);
        if set("HYPRLAND_INSTANCE_SIGNATURE") {
            Ok(Self::Hyprland)
        } else if set("NIRI_SOCKET") {
            Ok(Self::Niri)
        } else if set("SWAYSOCK") {
            Ok(Self::Sway)
        } else if set("WAYFIRE_SOCKET") || is("wayfire") {
            Ok(Self::Wayfire)
        } else if is("river") {
            Ok(Self::River)
        } else if is("kde") {
            Ok(Self::KWin)
        } else if set("LABWC_PID") || is("labwc") {
            Ok(Self::Labwc)
        } else if is("mango") {
            Ok(Self::Mango)
        } else if is("jay") {
            Ok(Self::Jay)
        } else if is("qtile") {
            Ok(Self::Qtile)
        } else {
            bail!(
                "unsupported or undetected compositor (supported: Hyprland, Niri, Sway, \
                 River, Wayfire, KWin, Labwc, Mango, Jay, Qtile). If yours is listed, set XDG_CURRENT_DESKTOP"
            )
        }
    }
}

impl Compositor {
    /// KWin offers no window list that ArchIdle can read.
    pub fn can_inspect_windows(self) -> bool {
        self != Self::KWin
    }
}

/// Exact, lower-case app_id / class values. No substring matching, so one
/// browser can never trigger another's switch.
fn aliases(cfg: &BrowserProtection) -> [(bool, &'static [&'static str]); 8] {
    [
        (cfg.firefox, &[
            "firefox", "org.mozilla.firefox", "firefox-esr", "firefox_firefox",
            "firefoxdeveloperedition", "firefox-developer-edition", "firefox-nightly",
        ]),
        (cfg.chrome, &[
            "google-chrome", "google-chrome-stable", "google-chrome-beta",
            "google-chrome-unstable", "com.google.chrome", "chrome",
        ]),
        (cfg.librewolf, &["librewolf", "io.gitlab.librewolf-community"]),
        (cfg.opera, &["opera", "opera-stable", "opera-beta", "com.opera.opera"]),
        (cfg.edge, &[
            "microsoft-edge", "microsoft-edge-stable", "microsoft-edge-beta",
            "microsoft-edge-dev", "msedge", "com.microsoft.edge",
        ]),
        (cfg.brave, &[
            "brave", "brave-browser", "brave-browser-beta", "brave-browser-nightly",
            "com.brave.browser",
        ]),
        (cfg.chromium, &[
            "chromium", "chromium-browser", "org.chromium.chromium", "ungoogled-chromium",
            "io.github.ungoogled_software.ungoogled_chromium",
        ]),
        (cfg.tor_browser, &[
            "tor browser", "tor-browser", "torbrowser",
            "org.torproject.torbrowser-launcher",
        ]),
    ]
}

fn is_protected_app(cfg: &BrowserProtection, id: &str) -> bool {
    let id = id.trim().to_lowercase();
    aliases(cfg)
        .iter()
        .any(|(on, names)| *on && names.contains(&id.as_str()))
}

/// Runs a compositor IPC command. coreutils `timeout` stops a hung IPC call.
fn query(program: &str, args: &[&str]) -> Result<Value> {
    let output = Command::new("timeout")
        .arg("5")
        .arg(program)
        .args(args)
        .output()
        .with_context(|| format!("cannot run {program}"))?;
    if !output.status.success() {
        bail!(
            "{program} failed ({}): {}",
            output.status,
            String::from_utf8_lossy(&output.stderr).trim()
        );
    }
    serde_json::from_slice(&output.stdout)
        .with_context(|| format!("{program} returned invalid JSON"))
}

/// True if an enabled browser has a fullscreen window on any workspace.
pub fn fullscreen_browser(compositor: Compositor, cfg: &BrowserProtection) -> Result<bool> {
    match compositor {
        Compositor::River
        | Compositor::Wayfire
        | Compositor::Labwc
        | Compositor::Mango
        | Compositor::Jay
        | Compositor::Qtile => Ok(crate::toplevel::windows()?
            .iter()
            .any(|(id, fullscreen)| *fullscreen && is_protected_app(cfg, id))),
        Compositor::KWin => Ok(false),
        Compositor::Hyprland => hyprland(&query("hyprctl", &["-j", "clients"])?, cfg),
        Compositor::Sway => Ok(sway(&query("swaymsg", &["-t", "get_tree", "-r"])?, cfg, false)),
        Compositor::Niri => {
            let windows = query("niri", &["msg", "--json", "windows"])?;
            let workspaces = query("niri", &["msg", "--json", "workspaces"])?;
            let outputs = query("niri", &["msg", "--json", "outputs"])?;
            niri(&windows, &workspaces, &outputs, cfg)
        }
    }
}

fn hyprland(clients: &Value, cfg: &BrowserProtection) -> Result<bool> {
    let clients = clients.as_array().context("hyprctl did not return a list")?;
    Ok(clients.iter().any(|c| {
        let fullscreen = match &c["fullscreen"] {
            // Newer releases: bit flags, 1 = maximized, 2 = fullscreen.
            Value::Number(n) => {
                (n.as_u64().unwrap_or(0) | c["fullscreenClient"].as_u64().unwrap_or(0)) & 2 != 0
            }
            // Older releases: bool, with fullscreenMode 1 meaning maximized.
            Value::Bool(b) => *b && c["fullscreenMode"].as_u64() != Some(1),
            _ => false,
        };
        fullscreen
            && ["class", "initialClass"]
                .iter()
                .any(|k| c[*k].as_str().is_some_and(|id| is_protected_app(cfg, id)))
    }))
}

fn sway(node: &Value, cfg: &BrowserProtection, inherited: bool) -> bool {
    // Sway reports fullscreen_mode = 1 on workspaces too, so only containers count.
    let container = matches!(node["type"].as_str(), Some("con" | "floating_con"));
    let fullscreen =
        inherited || (container && node["fullscreen_mode"].as_u64().unwrap_or(0) > 0);
    let id = node["app_id"]
        .as_str()
        .or_else(|| node["window_properties"]["class"].as_str());
    if fullscreen && id.is_some_and(|id| is_protected_app(cfg, id)) {
        return true;
    }
    ["nodes", "floating_nodes"].iter().any(|key| {
        node[*key]
            .as_array()
            .is_some_and(|children| children.iter().any(|c| sway(c, cfg, fullscreen)))
    })
}

/// Uses `is_fullscreen` when present. Otherwise infers it from the window size
/// matching its output's logical size, which is a heuristic.
fn niri(
    windows: &Value,
    workspaces: &Value,
    outputs: &Value,
    cfg: &BrowserProtection,
) -> Result<bool> {
    let windows = windows.as_array().context("niri did not return a window list")?;
    let workspaces = workspaces.as_array().context("niri did not return workspaces")?;
    let mut unknown = false;

    for w in windows {
        if !w["app_id"].as_str().is_some_and(|id| is_protected_app(cfg, id)) {
            continue;
        }
        if let Some(flag) = w["is_fullscreen"].as_bool() {
            if flag {
                return Ok(true);
            }
            continue;
        }
        let size = &w["layout"]["window_size"];
        let output = workspaces
            .iter()
            .find(|ws| ws["id"] == w["workspace_id"])
            .and_then(|ws| ws["output"].as_str());
        let logical = output.map(|name| &outputs[name]["logical"]);
        match (size[0].as_u64(), size[1].as_u64(), logical) {
            (Some(width), Some(height), Some(l))
                if l["width"].is_u64() && l["height"].is_u64() =>
            {
                if l["width"].as_u64() == Some(width) && l["height"].as_u64() == Some(height) {
                    return Ok(true);
                }
            }
            _ => unknown = true,
        }
    }
    if unknown {
        bail!("this niri version does not expose enough data to determine fullscreen state");
    }
    Ok(false)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn switches_are_independent() {
        let cfg = BrowserProtection { firefox: false, ..Default::default() };
        assert!(!is_protected_app(&cfg, "firefox"));
        assert!(is_protected_app(&cfg, "LibreWolf"));
        assert!(!is_protected_app(&cfg, "operator"));
    }

    #[test]
    fn hyprland_ignores_maximized() {
        let cfg = BrowserProtection::default();
        let client = |mode| json!([{ "class": "firefox", "fullscreen": mode }]);
        assert!(!hyprland(&client(1), &cfg).unwrap());
        assert!(hyprland(&client(2), &cfg).unwrap());
    }

    #[test]
    fn sway_ignores_workspace_flag() {
        let cfg = BrowserProtection::default();
        let tree = |mode| {
            json!({ "type": "workspace", "fullscreen_mode": 1, "nodes": [
                { "type": "con", "fullscreen_mode": mode, "app_id": "firefox" }
            ]})
        };
        assert!(!sway(&tree(0), &cfg, false));
        assert!(sway(&tree(1), &cfg, false));
    }

    #[test]
    fn niri_compares_with_output_size() {
        let cfg = BrowserProtection::default();
        let ws = json!([{ "id": 1, "output": "DP-1" }]);
        let out = json!({ "DP-1": { "logical": { "width": 1920, "height": 1080 } } });
        let win = |h| {
            json!([{ "app_id": "firefox", "workspace_id": 1,
                     "layout": { "window_size": [1920, h] } }])
        };
        assert!(niri(&win(1080), &ws, &out, &cfg).unwrap());
        assert!(!niri(&win(1040), &ws, &out, &cfg).unwrap());
    }
}
