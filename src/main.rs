//! E-Paper Dashboard
//!
//! Personal dashboard displaying quotes, date, calendar events, and weather.

mod config;
mod calendar;
mod weather;
mod quotes;
mod render;

use anyhow::Result;
use chrono::{Local, Duration, NaiveDate};
use it8951::types::DisplayMode;
use it8951::IT8951Builder;
use std::env;

fn main() -> Result<()> {
    println!("E-Paper Dashboard");

    // Parse command-line arguments
    let args: Vec<String> = env::args().collect();
    let date_override = if args.len() > 1 && args[1] == "--tomorrow" {
        let tomorrow = Local::now().date_naive() + Duration::days(1);
        println!("Using tomorrow's date: {}", tomorrow);
        Some(tomorrow)
    } else if args.len() > 1 {
        // Try to parse as date YYYY-MM-DD
        if let Ok(date) = NaiveDate::parse_from_str(&args[1], "%Y-%m-%d") {
            println!("Using date: {}", date);
            Some(date)
        } else {
            None
        }
    } else {
        None
    };

    // Load configuration
    let config = config::load("config.toml")?;

    // Initialize display
    let mut display = IT8951Builder::new()
        .vcom(config.display.vcom)
        .build()?;

    display.init()?;

    let width = display.width();
    let height = display.height();
    println!("Panel size: {}x{}", width, height);

    // Fetch data
    let quote = quotes::get_random_quote(&config.quotes.file)?;
    println!("Quote: {}", quote);

    let events = calendar::get_todays_events(&config.caldav)?;
    println!("Events: {} found", events.len());

    let weather = weather::get_current(&config.weather)?;
    println!("Weather: {}°, {}", weather.temperature, weather.description);

    // Render dashboard
    let framebuffer = render::dashboard(width, height, &quote, &events, &weather, date_override)?;

    // Display
    display.clear(0xFF)?;
    display.refresh(DisplayMode::Init)?;
    display.wait_display_ready()?;

    display.draw_framebuffer_full(&framebuffer, DisplayMode::Gc16)?;
    display.wait_display_ready()?;

    println!("Dashboard updated!");

    Ok(())
}
