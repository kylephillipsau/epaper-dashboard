//! Home Assistant: the outside weather, the room and the AC, and the sun.
//!
//! Everything is read with one long-lived token from a non-admin user. Each part
//! fails on its own: an AUX Cloud outage blanks the inside cell, not the strip.

use anyhow::{bail, Context, Result};
use chrono::{DateTime, Local};
use serde_json::{json, Value};
use std::time::Duration;

use crate::config::HomeAssistantConfig;

#[derive(Debug, Clone, PartialEq)]
pub struct Outside {
    pub temp: f64,
    /// Home Assistant's condition, e.g. "partlycloudy".
    pub condition: String,
    pub high: Option<f64>,
    /// First forecast hour later today with rain worth mentioning.
    pub rain_from: Option<DateTime<Local>>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Climate {
    Unavailable,
    Off,
    /// `action` is Home Assistant's hvac_action (cooling, heating, idle, fan, drying).
    On { action: String, target: Option<f64> },
}

#[derive(Debug, Clone, PartialEq)]
pub struct Inside {
    pub temp: Option<f64>,
    pub climate: Climate,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Sun {
    pub next_rising: DateTime<Local>,
    pub next_setting: DateTime<Local>,
}

#[derive(Debug, Default)]
pub struct Home {
    pub outside: Option<Outside>,
    pub inside: Option<Inside>,
    pub sun: Option<Sun>,
}

/// Rain below this many millimetres in an hour isn't worth a mention.
const RAIN_MM: f64 = 0.3;

pub fn fetch(cfg: &HomeAssistantConfig, now: DateTime<Local>) -> Home {
    let client = match reqwest::blocking::Client::builder().timeout(Duration::from_secs(10)).build() {
        Ok(c) => c,
        Err(e) => {
            eprintln!("home assistant: {:#}", e);
            return Home::default();
        }
    };
    let ha = Ha { client, cfg };

    let outside = (|| -> Result<Outside> {
        let state = ha.state(&cfg.weather_entity)?;
        let daily = ha.forecast("daily").unwrap_or_else(|e| {
            eprintln!("home assistant: daily forecast: {:#}", e);
            Value::Null
        });
        let hourly = ha.forecast("hourly").unwrap_or_else(|e| {
            eprintln!("home assistant: hourly forecast: {:#}", e);
            Value::Null
        });
        parse_outside(&state, &daily, &hourly, &cfg.weather_entity, now)
    })();
    let inside = (|| -> Result<Inside> {
        let sensor = ha.state(&cfg.inside_temp_entity).ok();
        let climate = ha.state(&cfg.climate_entity).ok();
        if sensor.is_none() && climate.is_none() {
            bail!("neither {} nor {} could be read", cfg.inside_temp_entity, cfg.climate_entity);
        }
        Ok(parse_inside(sensor.as_ref(), climate.as_ref()))
    })();
    let sun = ha.state(&cfg.sun_entity).and_then(|s| parse_sun(&s));

    Home {
        outside: log_err("outside", outside),
        inside: log_err("inside", inside),
        sun: log_err("sun", sun),
    }
}

fn log_err<T>(what: &str, r: Result<T>) -> Option<T> {
    r.map_err(|e| eprintln!("home assistant: {}: {:#}", what, e)).ok()
}

struct Ha<'a> {
    client: reqwest::blocking::Client,
    cfg: &'a HomeAssistantConfig,
}

impl Ha<'_> {
    fn state(&self, entity: &str) -> Result<Value> {
        let url = format!("{}/api/states/{}", self.cfg.url.trim_end_matches('/'), entity);
        let r = self.client.get(&url).bearer_auth(&self.cfg.token).send().with_context(|| format!("GET {}", entity))?;
        if !r.status().is_success() {
            bail!("GET {}: {}", entity, r.status());
        }
        r.json().with_context(|| format!("parsing {}", entity))
    }

    fn forecast(&self, kind: &str) -> Result<Value> {
        let url = format!("{}/api/services/weather/get_forecasts?return_response", self.cfg.url.trim_end_matches('/'));
        let body = json!({ "entity_id": self.cfg.weather_entity, "type": kind });
        let r = self.client.post(&url).bearer_auth(&self.cfg.token).json(&body).send().context("POST get_forecasts")?;
        if !r.status().is_success() {
            bail!("get_forecasts {}: {}", kind, r.status());
        }
        r.json().context("parsing get_forecasts")
    }
}

fn available(v: &Value) -> bool {
    !matches!(v["state"].as_str(), None | Some("unavailable") | Some("unknown"))
}

fn local_time(v: &Value) -> Option<DateTime<Local>> {
    DateTime::parse_from_rfc3339(v.as_str()?).ok().map(|t| t.with_timezone(&Local))
}

/// The forecast list from a get_forecasts response, or empty.
fn forecast_list<'a>(resp: &'a Value, entity: &str) -> &'a [Value] {
    resp["service_response"][entity]["forecast"].as_array().map(|v| v.as_slice()).unwrap_or(&[])
}

pub fn parse_outside(state: &Value, daily: &Value, hourly: &Value, entity: &str, now: DateTime<Local>) -> Result<Outside> {
    if !available(state) {
        bail!("{} is {}", entity, state["state"]);
    }
    let temp = state["attributes"]["temperature"].as_f64().context("weather has no temperature")?;
    let condition = state["state"].as_str().unwrap_or_default().to_string();
    let today = now.date_naive();
    // Forecast times are UTC; met.no's daily entry for today sits at local midday.
    let high = forecast_list(daily, entity)
        .iter()
        .find(|d| local_time(&d["datetime"]).map(|t| t.date_naive()) == Some(today))
        .and_then(|d| d["temperature"].as_f64());
    let rain_from = forecast_list(hourly, entity).iter().find_map(|h| {
        let t = local_time(&h["datetime"])?;
        let mm = h["precipitation"].as_f64().unwrap_or(0.0);
        (t.date_naive() == today && t > now && mm >= RAIN_MM).then_some(t)
    });
    Ok(Outside { temp, condition, high, rain_from })
}

pub fn parse_inside(sensor: Option<&Value>, climate: Option<&Value>) -> Inside {
    let sensor_temp = sensor
        .filter(|s| available(s))
        .and_then(|s| s["state"].as_str()?.parse::<f64>().ok());
    let climate_state = match climate {
        Some(c) if available(c) => {
            if c["state"].as_str() == Some("off") {
                Climate::Off
            } else {
                Climate::On {
                    action: c["attributes"]["hvac_action"]
                        .as_str()
                        .or(c["state"].as_str())
                        .unwrap_or_default()
                        .to_string(),
                    target: c["attributes"]["temperature"].as_f64(),
                }
            }
        }
        _ => Climate::Unavailable,
    };
    let temp = sensor_temp.or_else(|| {
        climate.filter(|c| available(c)).and_then(|c| c["attributes"]["current_temperature"].as_f64())
    });
    Inside { temp, climate: climate_state }
}

pub fn parse_sun(state: &Value) -> Result<Sun> {
    let a = &state["attributes"];
    Ok(Sun {
        next_rising: local_time(&a["next_rising"]).context("sun has no next_rising")?,
        next_setting: local_time(&a["next_setting"]).context("sun has no next_setting")?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    // Trimmed from real responses (2026-12-13) of the epaper user's token.
    const WEATHER: &str = include_str!("../tests/fixtures/state-weather.json");
    const DAILY: &str = include_str!("../tests/fixtures/forecast-daily.json");
    const HOURLY: &str = include_str!("../tests/fixtures/forecast-hourly.json");
    const CLIMATE_OFF: &str = include_str!("../tests/fixtures/state-climate-off.json");
    const INSIDE: &str = include_str!("../tests/fixtures/state-inside.json");
    const SUN: &str = include_str!("../tests/fixtures/state-sun.json");

    fn v(s: &str) -> Value {
        serde_json::from_str(s).unwrap()
    }

    #[test]
    fn outside_from_captures() {
        // 09:16 local on the capture day, as a fixed instant.
        let now = DateTime::parse_from_rfc3339("2026-12-12T22:16:00+00:00").unwrap().with_timezone(&Local);
        let o = parse_outside(&v(WEATHER), &v(DAILY), &v(HOURLY), "weather.forecast_home", now).unwrap();
        assert_eq!(o.condition, "partlycloudy");
        assert_eq!(o.temp, 23.6);
        // 0.3 mm at 01:00 UTC is midday in Melbourne, the same local day as `now`.
        // Elsewhere (other time zones running the tests) only the invariant holds.
        let noon = DateTime::parse_from_rfc3339("2026-12-13T01:00:00+00:00").unwrap().with_timezone(&Local);
        if noon.date_naive() == now.date_naive() {
            assert_eq!(o.rain_from, Some(noon));
            assert_eq!(o.high, Some(30.3));
        } else if let Some(r) = o.rain_from {
            assert!(r > now && r.date_naive() == now.date_naive());
        }
    }

    #[test]
    fn climate_off_and_unavailable() {
        let i = parse_inside(Some(&v(INSIDE)), Some(&v(CLIMATE_OFF)));
        assert_eq!(i.temp, Some(25.0));
        assert_eq!(i.climate, Climate::Off);
        let gone = json!({"state": "unavailable", "attributes": {"friendly_name": "x"}});
        let i = parse_inside(Some(&gone), Some(&gone));
        assert_eq!(i, Inside { temp: None, climate: Climate::Unavailable });
    }

    #[test]
    fn climate_cooling() {
        let mut c = v(CLIMATE_OFF);
        c["state"] = json!("cool");
        c["attributes"]["hvac_action"] = json!("cooling");
        c["attributes"]["temperature"] = json!(24.0);
        let i = parse_inside(None, Some(&c));
        assert_eq!(i.climate, Climate::On { action: "cooling".into(), target: Some(24.0) });
        assert_eq!(i.temp, Some(25.0)); // falls back to the climate's own reading
    }

    #[test]
    fn sun_times() {
        let s = parse_sun(&v(SUN)).unwrap();
        assert!(s.next_setting < s.next_rising);
    }

    #[test]
    fn weather_unavailable_is_an_error() {
        let gone = json!({"state": "unavailable", "attributes": {}});
        let now = Local::now();
        assert!(parse_outside(&gone, &Value::Null, &Value::Null, "weather.forecast_home", now).is_err());
    }
}
