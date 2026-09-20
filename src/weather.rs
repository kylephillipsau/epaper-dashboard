//! Weather data fetching from WeatherAPI.com.

use anyhow::{Context, Result};
use serde::Deserialize;
use crate::config::WeatherConfig;

#[derive(Debug)]
pub struct Weather {
    pub temperature: i32,
    pub feels_like: i32,
    pub description: String,
    pub icon: String,
    pub humidity: u32,
    pub wind_speed: f64,
}

#[derive(Deserialize)]
struct WeatherApiResponse {
    current: CurrentData,
}

#[derive(Deserialize)]
struct CurrentData {
    temp_c: f64,
    feelslike_c: f64,
    humidity: u32,
    wind_kph: f64,
    condition: ConditionData,
}

#[derive(Deserialize)]
struct ConditionData {
    text: String,
    icon: String,
}

pub fn get_current(config: &WeatherConfig) -> Result<Weather> {
    let url = format!(
        "https://api.weatherapi.com/v1/current.json?key={}&q={},{}",
        config.api_key, config.latitude, config.longitude
    );

    let client = reqwest::blocking::Client::builder()
        .timeout(std::time::Duration::from_secs(20))
        .build()?;
    let response: WeatherApiResponse = client
        .get(&url)
        .send()
        .with_context(|| "Failed to fetch weather data")?
        .json()
        .with_context(|| "Failed to parse weather response")?;

    Ok(Weather {
        temperature: response.current.temp_c.round() as i32,
        feels_like: response.current.feelslike_c.round() as i32,
        description: response.current.condition.text,
        icon: response.current.condition.icon,
        humidity: response.current.humidity,
        wind_speed: response.current.wind_kph,
    })
}
