//! Configuration loading and types.

use anyhow::{Context, Result};
use serde::Deserialize;
use std::fs;

#[derive(Debug, Deserialize)]
pub struct Config {
    /// Kept for old config files; the panel is driven by paper-tty now.
    #[serde(default)]
    #[allow(dead_code)]
    pub display: Option<DisplayConfig>,
    pub caldav: Option<CalDavConfig>,
    pub weather: Option<WeatherConfig>,
    pub quotes: QuotesConfig,
    #[serde(default)]
    pub output: OutputConfig,
}

#[derive(Debug, Deserialize)]
pub struct DisplayConfig {
    #[allow(dead_code)]
    pub vcom: Option<u16>,
}

/// Where the rendered dashboard goes.
#[derive(Debug, Deserialize)]
#[serde(default)]
pub struct OutputConfig {
    /// PNG path. Default: ~/.cache/epaper-dashboard/dashboard.png
    pub png: Option<String>,
    /// Size to render at. Default: the size of the first Sway output.
    pub width: Option<u16>,
    pub height: Option<u16>,
    /// Set the rendered PNG as the Sway wallpaper after rendering.
    pub apply_to_sway: bool,
    /// Height of a bar (e.g. waybar) along the top of the output. When set, the
    /// dashboard's own menu bar is not drawn and the desktop starts below it.
    pub top_inset: u16,
}

impl Default for OutputConfig {
    fn default() -> Self {
        Self { png: None, width: None, height: None, apply_to_sway: true, top_inset: 0 }
    }
}

#[derive(Debug, Deserialize)]
pub struct CalDavConfig {
    pub url: String,
    pub username: String,
    pub password: String,
}

#[derive(Debug, Deserialize)]
pub struct WeatherConfig {
    pub api_key: String,
    pub latitude: f64,
    pub longitude: f64,
}

#[derive(Debug, Deserialize)]
pub struct QuotesConfig {
    pub file: String,
}

pub fn load(path: &str) -> Result<Config> {
    let content = fs::read_to_string(path)
        .with_context(|| format!("Failed to read config file: {}", path))?;

    let config: Config = toml::from_str(&content)
        .with_context(|| "Failed to parse config file")?;

    Ok(config)
}
