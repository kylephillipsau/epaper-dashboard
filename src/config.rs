//! Configuration. Sections this version doesn't know (`[display]`, `[caldav]`,
//! `[weather]` from older files) are ignored, so an old config still renders.

use anyhow::{Context, Result};
use serde::Deserialize;
use std::fs;
use std::path::PathBuf;

#[derive(Debug, Deserialize)]
pub struct Config {
    pub home_assistant: Option<HomeAssistantConfig>,
    #[serde(default)]
    pub art: ArtConfig,
    pub quotes: QuotesConfig,
    #[serde(default)]
    pub output: OutputConfig,
}

#[derive(Debug, Deserialize)]
pub struct HomeAssistantConfig {
    #[serde(default = "default_ha_url")]
    pub url: String,
    pub token: String,
    #[serde(default = "default_weather_entity")]
    pub weather_entity: String,
    #[serde(default = "default_climate_entity")]
    pub climate_entity: String,
    #[serde(default = "default_inside_entity")]
    pub inside_temp_entity: String,
    #[serde(default = "default_sun_entity")]
    pub sun_entity: String,
    /// What the strip calls the air conditioner.
    #[serde(default = "default_climate_name")]
    pub climate_name: String,
}

fn default_ha_url() -> String { "http://127.0.0.1:8123".into() }
fn default_weather_entity() -> String { "weather.forecast_home".into() }
fn default_climate_entity() -> String { "climate.ac_air_conditioner".into() }
fn default_inside_entity() -> String { "sensor.ac_ambient_temperature".into() }
fn default_sun_entity() -> String { "sun.sun".into() }
fn default_climate_name() -> String { "AC".into() }

#[derive(Debug, Deserialize)]
#[serde(default)]
pub struct ArtConfig {
    /// The list of artworks (art.toml in the repo).
    pub file: String,
    /// Where processed images and the rotation state are kept.
    /// Default: ~/.cache/epaper-dashboard
    pub cache_dir: Option<String>,
    /// Cap on the image cache, in megabytes. The oldest images go first.
    pub max_mb: u64,
}

impl Default for ArtConfig {
    fn default() -> Self {
        Self { file: "art.toml".into(), cache_dir: None, max_mb: 40 }
    }
}

#[derive(Debug, Deserialize)]
pub struct QuotesConfig {
    pub file: String,
}

#[derive(Debug, Deserialize)]
#[serde(default)]
pub struct OutputConfig {
    /// PNG path. Default: <cache_dir>/dashboard.png
    pub png: Option<String>,
    /// Size to render at. Default: the size of the first Sway output.
    pub width: Option<u16>,
    pub height: Option<u16>,
    /// Set the rendered PNG as the Sway wallpaper after rendering.
    pub apply_to_sway: bool,
    /// Height of a bar (e.g. waybar) along the top of the output. 0 draws the
    /// page's own menu bar; anything else leaves that much room for a real bar.
    pub top_inset: u16,
}

impl Default for OutputConfig {
    fn default() -> Self {
        Self { png: None, width: None, height: None, apply_to_sway: true, top_inset: 0 }
    }
}

impl Config {
    pub fn cache_dir(&self) -> PathBuf {
        match &self.art.cache_dir {
            Some(d) => expand_home(d),
            None => {
                let base = std::env::var("XDG_CACHE_HOME").map(PathBuf::from).unwrap_or_else(|_| {
                    PathBuf::from(std::env::var("HOME").unwrap_or_default()).join(".cache")
                });
                base.join("epaper-dashboard")
            }
        }
    }
}

fn expand_home(p: &str) -> PathBuf {
    match p.strip_prefix("~/") {
        Some(rest) => PathBuf::from(std::env::var("HOME").unwrap_or_default()).join(rest),
        None => PathBuf::from(p),
    }
}

pub fn load(path: &str) -> Result<Config> {
    let content = fs::read_to_string(path).with_context(|| format!("reading config file {}", path))?;
    toml::from_str(&content).context("parsing config file")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The shape of the config on the Pi before this version: it must still load.
    #[test]
    fn old_config_still_loads() {
        let old = r#"
[display]
vcom = 1480
[caldav]
url = "https://example.com/cal/"
username = "u"
password = "p"
[weather]
api_key = "k"
latitude = -33.0
longitude = 151.0
[quotes]
file = "quotes.txt"
[output]
top_inset = 22
"#;
        let c: Config = toml::from_str(old).unwrap();
        assert!(c.home_assistant.is_none());
        assert_eq!(c.output.top_inset, 22);
        assert_eq!(c.art.file, "art.toml");
    }

    #[test]
    fn new_config_defaults() {
        let new = r#"
[home_assistant]
token = "t"
[quotes]
file = "quotes.txt"
"#;
        let c: Config = toml::from_str(new).unwrap();
        let ha = c.home_assistant.unwrap();
        assert_eq!(ha.url, "http://127.0.0.1:8123");
        assert_eq!(ha.weather_entity, "weather.forecast_home");
        assert_eq!(c.output.top_inset, 0);
        assert_eq!(c.art.max_mb, 40);
    }
}
