//! Configuration loading and types.

use anyhow::{Context, Result};
use serde::Deserialize;
use std::fs;

#[derive(Debug, Deserialize)]
pub struct Config {
    pub display: DisplayConfig,
    pub caldav: CalDavConfig,
    pub weather: WeatherConfig,
    pub quotes: QuotesConfig,
}

#[derive(Debug, Deserialize)]
pub struct DisplayConfig {
    pub vcom: u16,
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
