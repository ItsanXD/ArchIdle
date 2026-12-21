//! Configuration loading, creation and validation.

use anyhow::{bail, Context, Result};
use serde::Deserialize;
use std::{fs, io::Write, path::PathBuf};

const DEFAULT_CONFIG: &str = include_str!("../config/config.toml");
/// The protocol takes a u32 number of milliseconds.
const MAX_TIMEOUT_MINUTES: u32 = u32::MAX / 60_000;

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    pub idle: Idle,
    pub browser_protection: BrowserProtection,
    pub animation: Animation,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Idle {
    pub timeout_minutes: u32,
}

impl Default for Idle {
    fn default() -> Self {
        Self { timeout_minutes: 30 }
    }
}

impl Idle {
    pub fn timeout_ms(&self) -> u32 {
        self.timeout_minutes * 60_000
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct BrowserProtection {
    pub enabled: bool,
    pub check_interval_seconds: u32,
    pub firefox: bool,
    pub chrome: bool,
    pub librewolf: bool,
    pub opera: bool,
    pub edge: bool,
    pub brave: bool,
    pub chromium: bool,
    pub tor_browser: bool,
}

impl Default for BrowserProtection {
    fn default() -> Self {
        Self {
            enabled: true,
            check_interval_seconds: 10,
            firefox: true,
            chrome: true,
            librewolf: true,
            opera: true,
            edge: true,
            brave: true,
            chromium: true,
            tor_browser: true,
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Animation {
    pub particle_count: usize,
    pub speed: f64,
    pub link_distance: f64,
    pub particle_size: f64,
    pub fps: u32,
    pub background_color: String,
    pub particle_colors: Vec<String>,
}

impl Default for Animation {
    fn default() -> Self {
        Self {
            particle_count: 90,
            speed: 35.0,
            link_distance: 120.0,
            particle_size: 2.2,
            fps: 60,
            background_color: "#000000".into(),
            particle_colors: ["#7aa2f7", "#bb9af7", "#7dcfff", "#c0caf5"]
                .map(String::from)
                .to_vec(),
        }
    }
}

pub type Rgb = (f64, f64, f64);

pub fn parse_color(s: &str) -> Result<Rgb> {
    let hex = s.strip_prefix('#').unwrap_or("");
    if hex.len() != 6 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        bail!("invalid colour {s:?}: expected \"#RRGGBB\"");
    }
    let n = u32::from_str_radix(hex, 16)?;
    let channel = |shift: u32| f64::from((n >> shift) & 0xff) / 255.0;
    Ok((channel(16), channel(8), channel(0)))
}

impl Config {
    pub fn path() -> Result<PathBuf> {
        let dir = dirs::config_dir().context("cannot locate the user configuration directory")?;
        Ok(dir.join("archidle").join("config.toml"))
    }

    /// Loads the configuration, writing the commented default on first launch.
    pub fn load() -> Result<Self> {
        let path = Self::path()?;
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir).with_context(|| format!("cannot create {}", dir.display()))?;
        }
        match fs::OpenOptions::new().write(true).create_new(true).open(&path) {
            Ok(mut file) => file
                .write_all(DEFAULT_CONFIG.as_bytes())
                .with_context(|| format!("cannot write {}", path.display()))?,
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(e) => return Err(e).with_context(|| format!("cannot create {}", path.display())),
        }
        let text = fs::read_to_string(&path)
            .with_context(|| format!("cannot read {}", path.display()))?;
        Self::parse(&text).with_context(|| format!("invalid configuration in {}", path.display()))
    }

    fn parse(text: &str) -> Result<Self> {
        let config: Self = toml::from_str(text)?;
        config.validate()?;
        Ok(config)
    }

    fn validate(&self) -> Result<()> {
        if !(1..=MAX_TIMEOUT_MINUTES).contains(&self.idle.timeout_minutes) {
            bail!("idle.timeout_minutes must be between 1 and {MAX_TIMEOUT_MINUTES}");
        }
        if !(1..=3600).contains(&self.browser_protection.check_interval_seconds) {
            bail!("browser_protection.check_interval_seconds must be between 1 and 3600");
        }
        let a = &self.animation;
        if !(1..=1000).contains(&a.particle_count) {
            bail!("animation.particle_count must be between 1 and 1000");
        }
        if !(1.0..=1000.0).contains(&a.speed) {
            bail!("animation.speed must be between 1 and 1000");
        }
        if !(0.0..=1000.0).contains(&a.link_distance) {
            bail!("animation.link_distance must be between 0 and 1000");
        }
        if !(0.5..=20.0).contains(&a.particle_size) {
            bail!("animation.particle_size must be between 0.5 and 20");
        }
        if !(1..=240).contains(&a.fps) {
            bail!("animation.fps must be between 1 and 240");
        }
        if a.particle_colors.is_empty() {
            bail!("animation.particle_colors must not be empty");
        }
        parse_color(&a.background_color)?;
        for c in &a.particle_colors {
            parse_color(c)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shipped_config_is_valid() {
        let c = Config::parse(DEFAULT_CONFIG).unwrap();
        assert_eq!(c.idle.timeout_ms(), 1_800_000);
        assert_eq!(c.browser_protection.check_interval_seconds, 10);
    }

    #[test]
    fn rejects_bad_values() {
        assert!(Config::parse("[idle]\ntimeout_minutes = 0").is_err());
        assert!(Config::parse("[idle]\ntimeout = 5").is_err());
        assert!(Config::parse("[animation]\nbackground_color = \"red\"").is_err());
    }
}
