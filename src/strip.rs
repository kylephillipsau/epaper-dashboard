//! The strip along the bottom: outside, inside, and the sun.
//!
//! Values change only when they've really moved: a temperature has to differ from
//! what's on screen by a full degree, so a reading sitting on 23.5 doesn't redraw
//! the panel every five minutes.

use chrono::{DateTime, Local, NaiveDate, TimeZone};

use crate::ha::{Climate, Home};

#[derive(Debug, Clone, PartialEq)]
pub struct Cell {
    pub label: String,
    pub value: String,
    pub sub: String,
    /// Home Assistant weather condition, for the icon.
    pub icon: Option<String>,
}

/// What the strip showed last time, kept between runs.
#[derive(Debug, Default, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Shown {
    pub outside: Option<i32>,
    pub inside: Option<i32>,
}

pub fn build(home: &Home, climate_name: &str, today: NaiveDate, shown: &mut Shown) -> [Cell; 3] {
    [outside(home, shown), inside(home, climate_name, shown), sun(home, today)]
}

fn steady(raw: f64, shown: &mut Option<i32>) -> i32 {
    let v = match *shown {
        Some(s) if (raw - s as f64).abs() < 1.0 => s,
        _ => raw.round() as i32,
    };
    *shown = Some(v);
    v
}

fn outside(home: &Home, shown: &mut Shown) -> Cell {
    let Some(o) = &home.outside else {
        return Cell { label: "Outside".into(), value: "—".into(), sub: "Weather unavailable".into(), icon: None };
    };
    let t = steady(o.temp, &mut shown.outside);
    let mut sub = describe(&o.condition).to_string();
    if let Some(h) = o.high {
        sub += &format!(" · high {}°", h.round() as i32);
    }
    if matches!(o.condition.as_str(), "rainy" | "pouring" | "lightning-rainy") {
        // Already raining: the condition says so.
    } else if let Some(r) = o.rain_from {
        sub += &format!(", rain {}", hour(r));
    }
    Cell { label: "Outside".into(), value: format!("{}°", t), sub, icon: Some(icon_for(&o.condition, is_night(home))) }
}

fn inside(home: &Home, name: &str, shown: &mut Shown) -> Cell {
    let Some(i) = &home.inside else {
        return Cell { label: "Inside".into(), value: "—".into(), sub: format!("{} unavailable", name), icon: None };
    };
    let value = match i.temp {
        Some(t) => format!("{}°", steady(t, &mut shown.inside)),
        None => "—".into(),
    };
    let target = |t: &Option<f64>| t.map(|t| format!(" to {}°", fmt_half(t))).unwrap_or_default();
    let sub = match &i.climate {
        Climate::Unavailable => format!("{} unavailable", name),
        Climate::Off => format!("{} off", name),
        Climate::On { action, target: t } => match action.as_str() {
            "cooling" => format!("{} cooling{}", name, target(t)),
            "heating" => format!("{} heating{}", name, target(t)),
            "drying" => format!("{} drying", name),
            "fan" => format!("{} fan only", name),
            _ => format!("{} on{}", name, t.map(|t| format!(", set {}°", fmt_half(t))).unwrap_or_default()),
        },
    };
    Cell { label: "Inside".into(), value, sub, icon: None }
}

fn sun(home: &Home, today: NaiveDate) -> Cell {
    let moon = moon_phase(today);
    let Some(s) = &home.sun else {
        return Cell { label: "Moon".into(), value: capitalise(moon), sub: String::new(), icon: None };
    };
    let (label, at, other_label, other) = if s.next_setting < s.next_rising {
        ("Sunset", s.next_setting, "Sunrise", s.next_rising)
    } else {
        ("Sunrise", s.next_rising, "Sunset", s.next_setting)
    };
    Cell {
        label: label.into(),
        value: clock(at),
        sub: format!("{} {} · {} moon", other_label, clock(other), moon),
        icon: None,
    }
}

/// Night when the next sunrise comes before the next sunset.
fn is_night(home: &Home) -> bool {
    home.sun.as_ref().is_some_and(|s| s.next_rising < s.next_setting)
}

/// The icon name for a condition: met.no reports "clear-night" itself, but
/// "partlycloudy" and "sunny" need the night variant chosen here.
fn icon_for(condition: &str, night: bool) -> String {
    match (condition, night) {
        ("sunny", true) => "clear-night",
        ("partlycloudy", true) => "partlycloudy-night",
        ("clear-night", false) => "sunny",
        ("exceptional", _) => "cloudy",
        (c, _) => c,
    }
    .to_string()
}

fn fmt_half(t: f64) -> String {
    if (t - t.round()).abs() < 0.01 { format!("{}", t.round() as i32) } else { format!("{:.1}", t) }
}

fn clock(t: DateTime<Local>) -> String {
    t.format("%-I:%M %P").to_string()
}

fn hour(t: DateTime<Local>) -> String {
    t.format("%-I %P").to_string()
}

fn capitalise(s: &str) -> String {
    let mut c = s.chars();
    c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
}

pub fn describe(condition: &str) -> &'static str {
    match condition {
        "clear-night" => "Clear",
        "cloudy" => "Cloudy",
        "exceptional" => "Unusual weather",
        "fog" => "Fog",
        "hail" => "Hail",
        "lightning" => "Thunder",
        "lightning-rainy" => "Storms",
        "partlycloudy" => "Partly cloudy",
        "pouring" => "Heavy rain",
        "rainy" => "Rain",
        "snowy" => "Snow",
        "snowy-rainy" => "Sleet",
        "sunny" => "Sunny",
        "windy" | "windy-variant" => "Windy",
        _ => "",
    }
}

/// The moon's phase at local noon on `day`, from the mean synodic month. Good to
/// within about a day, which is all an eight-way name needs.
pub fn moon_phase(day: NaiveDate) -> &'static str {
    const SYNODIC: f64 = 29.530588853;
    const NEW_MOON_2000: i64 = 947_182_440; // 2000-01-06 18:14 UTC
    let noon = Local
        .from_local_datetime(&day.and_hms_opt(12, 0, 0).unwrap())
        .earliest()
        .map(|t| t.timestamp())
        .unwrap_or(NEW_MOON_2000);
    let age = ((noon - NEW_MOON_2000) as f64 / 86400.0).rem_euclid(SYNODIC);
    let i = ((age / SYNODIC * 8.0) + 0.5).floor() as usize % 8;
    ["new", "waxing crescent", "first quarter", "waxing gibbous", "full", "waning gibbous", "last quarter", "waning crescent"][i]
}

#[cfg(test)]
mod tests {
    #[test]
    fn night_icons() {
        assert_eq!(icon_for("sunny", true), "clear-night");
        assert_eq!(icon_for("partlycloudy", true), "partlycloudy-night");
        assert_eq!(icon_for("partlycloudy", false), "partlycloudy");
        assert_eq!(icon_for("rainy", true), "rainy");
        assert_eq!(icon_for("exceptional", false), "cloudy");
    }

    use super::*;
    use crate::ha::{Inside, Outside, Sun};

    #[test]
    fn steady_needs_a_full_degree() {
        let mut s = None;
        assert_eq!(steady(23.4, &mut s), 23);
        assert_eq!(steady(23.9, &mut s), 23);
        assert_eq!(steady(22.1, &mut s), 23);
        assert_eq!(steady(24.0, &mut s), 24);
    }

    #[test]
    fn moon_known_dates() {
        // Full moon 2024-04-23, new moon 2024-04-08, first quarter 2024-04-15 (UTC-ish).
        assert_eq!(moon_phase(NaiveDate::from_ymd_opt(2024, 4, 23).unwrap()), "full");
        assert_eq!(moon_phase(NaiveDate::from_ymd_opt(2024, 4, 8).unwrap()), "new");
        assert_eq!(moon_phase(NaiveDate::from_ymd_opt(2024, 4, 15).unwrap()), "first quarter");
    }

    #[test]
    fn cells_read_well() {
        let now = Local::now();
        let home = Home {
            outside: Some(Outside {
                temp: 23.6,
                condition: "partlycloudy".into(),
                high: Some(30.3),
                rain_from: Some(Local.with_ymd_and_hms(2026, 12, 13, 16, 0, 0).unwrap()),
            }),
            inside: Some(Inside { temp: Some(25.0), climate: Climate::On { action: "cooling".into(), target: Some(24.0) } }),
            sun: Some(Sun { next_rising: now + chrono::Duration::hours(10), next_setting: now + chrono::Duration::hours(2) }),
        };
        let mut shown = Shown::default();
        let [o, i, s] = build(&home, "Rinnai", now.date_naive(), &mut shown);
        assert_eq!(o.value, "24°");
        assert_eq!(o.sub, "Partly cloudy · high 30°, rain 4 pm");
        assert_eq!(i.sub, "Rinnai cooling to 24°");
        assert_eq!(s.label, "Sunset");
        assert!(s.sub.starts_with("Sunrise "));
        assert_eq!(shown, Shown { outside: Some(24), inside: Some(25) });

        let [o, i, _] = build(&Home::default(), "Rinnai", now.date_naive(), &mut shown);
        assert_eq!((o.value.as_str(), o.sub.as_str()), ("—", "Weather unavailable"));
        assert_eq!(i.sub, "Rinnai unavailable");
    }
}
