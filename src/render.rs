//! Dashboard rendering - Classic Macintosh style interface.

use anyhow::Result;
use chrono::{Local, NaiveDate};
use it8951::graphics::Framebuffer;
use ab_glyph::{FontRef, PxScale};
use crate::calendar::Event;
use crate::weather::Weather;

// Embed DejaVu Sans font
const FONT_DATA: &[u8] = include_bytes!("../fonts/DejaVuSans.ttf");

// Classic Mac colors (grayscale)
const WHITE: u8 = 0xFF;
const BLACK: u8 = 0x00;
const DESKTOP_GRAY: u8 = 0xC0;  // Light gray for desktop
const TITLE_BAR_GRAY: u8 = 0xFF;  // White title bar background

// Menu bar height
const MENU_BAR_HEIGHT: u16 = 28;

pub fn dashboard(
    width: u16,
    height: u16,
    quote: &str,
    events: &[Event],
    weather: Option<&Weather>,
    date_override: Option<NaiveDate>,
    top_inset: u16,
) -> Result<Framebuffer> {
    let mut fb = Framebuffer::new(width, height);

    // Fill entire screen with black (area outside content)
    fb.clear(BLACK);

    let font = FontRef::try_from_slice(FONT_DATA)?;

    // The frame is rendered at the visible size (paper-tty applies the bezel
    // margins), so the page fills the whole canvas.
    let padding_x = 0u16;
    let padding_y = 0u16;

    let content_x = padding_x;
    let content_y = padding_y;
    let content_width = width - padding_x * 2;
    let content_height = height - padding_y * 2;

    // Fill content area with desktop gray (inside the black border)
    fb.draw_rect(content_x + 2, content_y + 2, content_width - 4, content_height - 4, DESKTOP_GRAY, true);

    // Draw outer border (double line for classic Mac look)
    fb.draw_rect(content_x, content_y, content_width, content_height, BLACK, false);
    fb.draw_rect(content_x + 1, content_y + 1, content_width - 2, content_height - 2, BLACK, false);

    // === MENU BAR (white strip at top) ===
    // When a real bar (waybar) occupies the top `top_inset` pixels it plays the
    // menu bar's part and the drawn one is skipped.
    let (desktop_y, desktop_height) = if top_inset > 0 {
        let inset = top_inset.min(content_height / 4);
        fb.draw_rect(content_x + 2, content_y + 2, content_width - 4, inset, WHITE, true);
        fb.draw_line(content_x, content_y + inset, content_x + content_width - 1, content_y + inset, BLACK);
        (content_y + inset + 1, content_height - inset - 4)
    } else {
        let menu_y = content_y + 2;
        fb.draw_rect(content_x + 2, menu_y, content_width - 4, MENU_BAR_HEIGHT, WHITE, true);

        // Menu bar bottom border
        fb.draw_line(content_x, menu_y + MENU_BAR_HEIGHT, content_x + content_width - 1, menu_y + MENU_BAR_HEIGHT, BLACK);

        // Draw Apple logo (centered vertically in menu bar)
        draw_apple_logo(&mut fb, content_x + 12, menu_y + 6);

        // Draw menu items
        let menu_text_y = menu_y + 20;
        let mut menu_x = content_x + 45;

        draw_text(&mut fb, &font, menu_x, menu_text_y, 18.0, "File");
        menu_x += 55;
        draw_text(&mut fb, &font, menu_x, menu_text_y, 18.0, "Edit");
        menu_x += 55;
        draw_text(&mut fb, &font, menu_x, menu_text_y, 18.0, "View");
        menu_x += 60;
        draw_text(&mut fb, &font, menu_x, menu_text_y, 18.0, "Special");

        // Desktop area starts below menu bar
        (menu_y + MENU_BAR_HEIGHT + 1, content_height - MENU_BAR_HEIGHT - 4)
    };

    // Get date string
    let date_str = if let Some(date) = date_override {
        date.format("%A, %B %-d").to_string()
    } else {
        Local::now().format("%A, %B %-d").to_string()
    };

    // === LAYOUT: Position windows on desktop ===
    let window_margin = 15u16;
    let window_gap = 12u16;

    // Top row: Date window (left) and Weather window (right)
    let top_row_y = desktop_y + window_margin;
    let top_row_height = 110u16;
    let half_width = (content_width - window_margin * 2 - window_gap) / 2;

    // Date/Calendar window (top left)
    let date_win_x = content_x + window_margin;
    draw_mac_window(&mut fb, &font, date_win_x, top_row_y, half_width, top_row_height, "Calendar");
    draw_text(&mut fb, &font, date_win_x + 15, top_row_y + 65, 28.0, &date_str);

    // Weather window (top right)
    let weather_win_x = date_win_x + half_width + window_gap;
    draw_mac_window(&mut fb, &font, weather_win_x, top_row_y, half_width, top_row_height, "Weather");

    match weather {
        Some(weather) => {
            // Weather icon
            let icon_size = 50u16;
            let icon_x = weather_win_x + half_width - icon_size - 20;
            let icon_y = top_row_y + 35;
            draw_weather_icon(&mut fb, icon_x, icon_y, icon_size, &weather.description);

            // Weather text
            let temp_str = format!("{}°", weather.temperature);
            draw_text(&mut fb, &font, weather_win_x + 15, top_row_y + 55, 36.0, &temp_str);
            draw_text(&mut fb, &font, weather_win_x + 15, top_row_y + 80, 16.0, &weather.description);
            draw_text(&mut fb, &font, weather_win_x + 15, top_row_y + 98, 14.0, &format!("Feels like {}°", weather.feels_like));
        }
        None => {
            draw_text(&mut fb, &font, weather_win_x + 15, top_row_y + 65, 18.0, "Weather unavailable");
        }
    }

    // Middle: Events window (full width), sized for a few lines; the quote gets the rest
    let events_y = top_row_y + top_row_height + window_gap;
    let event_line_height = 32u16;
    let max_events = 3usize;
    let events_height = 45 + event_line_height * max_events as u16;
    let events_width = content_width - window_margin * 2;

    draw_mac_window(&mut fb, &font, date_win_x, events_y, events_width, events_height, "Today's Schedule");

    // Draw events
    let event_start_y = events_y + 45;

    if events.is_empty() {
        let msg = if date_override.is_some() { "No events scheduled" } else { "No events scheduled for today" };
        draw_text(&mut fb, &font, date_win_x + 20, event_start_y + 20, 20.0, msg);
    } else {
        for (i, event) in events.iter().take(max_events).enumerate() {
            let y = event_start_y + (i as u16 * event_line_height);
            let event_text = if let Some(time) = &event.start_time {
                format!("• {} - {}", time, event.summary)
            } else {
                format!("• {}", event.summary)
            };
            draw_text(&mut fb, &font, date_win_x + 20, y, 18.0, &event_text);
        }
    }

    // Bottom: Quote window (Notepad style)
    let quote_y = events_y + events_height + window_gap;
    let quote_height = content_y + content_height - quote_y - window_margin - 1;

    draw_mac_window(&mut fb, &font, date_win_x, quote_y, events_width, quote_height, "Stickies");

    // Parse quote to separate text from author (format: "quote" - Author)
    let (quote_text, author) = if let Some(dash_pos) = quote.rfind(" - ") {
        let text = quote[..dash_pos].trim().trim_matches('"');
        let auth = &quote[dash_pos + 3..];
        (text.to_string(), Some(auth.to_string()))
    } else {
        (quote.trim_matches('"').to_string(), None)
    };

    // Quote: fill the window, pick the largest size (from a small ladder) at
    // which the wrapped text fits, so short quotes are big and long ones still fit.
    let title_bar_height = 22u16;
    let inner_x = date_win_x + 30;
    let inner_w = events_width - 60;
    let content_area_top = quote_y + title_bar_height;
    let content_area_height = quote_height - title_bar_height;
    let author_font_size = 24.0f32;
    let author_height = 30u16;
    let gap_before_author = 22u16;

    let mut chosen: Option<(f32, u16, Vec<String>)> = None;
    for &size in &[56.0f32, 50.0, 44.0, 40.0, 36.0, 32.0, 28.0, 24.0] {
        let line_height = (size * 1.25) as u16;
        let wrapped = wrap_text_measured(&font, size, &quote_text, inner_w);
        let total = line_height * wrapped.len() as u16
            + if author.is_some() { gap_before_author + author_height } else { 0 };
        let widest = wrapped.iter().map(|l| measure_text_width(&font, size, l)).max().unwrap_or(0);
        if total + 40 <= content_area_height && widest <= inner_w {
            chosen = Some((size, line_height, wrapped));
            break;
        }
    }
    let (quote_font_size, quote_line_height, wrapped) = chosen.unwrap_or_else(|| {
        (24.0, 30, wrap_text_measured(&font, 24.0, &quote_text, inner_w))
    });

    let total_quote_height = quote_line_height * wrapped.len() as u16;
    let total_content_height = total_quote_height
        + if author.is_some() { gap_before_author + author_height } else { 0 };
    let start_y = content_area_top + content_area_height.saturating_sub(total_content_height) / 2;

    // Draw each line of the quote, centered horizontally
    for (i, line) in wrapped.iter().enumerate() {
        let y = start_y + (i as u16 * quote_line_height) + (quote_font_size * 0.8) as u16;
        let line_width = measure_text_width(&font, quote_font_size, line);
        let line_x = inner_x + inner_w.saturating_sub(line_width) / 2;
        draw_text(&mut fb, &font, line_x, y, quote_font_size, line);
    }

    // Draw author below quote, centered
    if let Some(auth) = author {
        let author_y = start_y + total_quote_height + gap_before_author + (author_font_size * 0.8) as u16;
        let author_text = format!("— {}", auth);
        let author_width = measure_text_width(&font, author_font_size, &author_text);
        let author_x = inner_x + inner_w.saturating_sub(author_width) / 2;
        draw_text(&mut fb, &font, author_x, author_y, author_font_size, &author_text);
    }

    Ok(fb)
}

/// Draw a classic Macintosh window with title bar
fn draw_mac_window(fb: &mut Framebuffer, font: &FontRef, x: u16, y: u16, width: u16, height: u16, title: &str) {
    let title_bar_height = 22u16;

    // Window shadow (offset by 2 pixels)
    fb.draw_rect(x + 2, y + 2, width, height, BLACK, true);

    // Window background (white)
    fb.draw_rect(x, y, width, height, WHITE, true);

    // Window border
    fb.draw_rect(x, y, width, height, BLACK, false);

    // Title bar background (white with stripes)
    fb.draw_rect(x + 1, y + 1, width - 2, title_bar_height, WHITE, true);

    // Title bar horizontal lines (classic Mac look)
    for i in 0..6 {
        let line_y = y + 4 + (i * 3);
        if line_y < y + title_bar_height - 2 {
            fb.draw_line(x + 25, line_y, x + width - 10, line_y, BLACK);
        }
    }

    // Close box
    let close_box_size = 12u16;
    let close_box_x = x + 8;
    let close_box_y = y + (title_bar_height - close_box_size) / 2 + 1;
    fb.draw_rect(close_box_x, close_box_y, close_box_size, close_box_size, WHITE, true);
    fb.draw_rect(close_box_x, close_box_y, close_box_size, close_box_size, BLACK, false);

    // Title bar bottom border
    fb.draw_line(x, y + title_bar_height, x + width - 1, y + title_bar_height, BLACK);

    // Draw title text (centered, with white background to cut through lines)
    let title_width = (title.len() as u16) * 9;  // Approximate width
    let title_x = x + (width - title_width) / 2;
    let title_bg_x = title_x - 8;
    let title_bg_width = title_width + 16;

    // White rectangle behind title
    fb.draw_rect(title_bg_x, y + 2, title_bg_width, title_bar_height - 4, WHITE, true);

    // Title text
    draw_text(fb, font, title_x, y + 16, 14.0, title);
}

/// Draw the Apple logo (classic Macintosh style)
fn draw_apple_logo(fb: &mut Framebuffer, x: u16, y: u16) {
    // Classic Apple logo with two-lobe top and proper shape
    let pixels = [
        "       ███    ",
        "      ███     ",
        "              ",
        "  ███   ███   ",
        " ███████████  ",
        "██████████████",
        "█████████████ ",
        "████████████  ",
        "████████████  ",
        "█████████████ ",
        "██████████████",
        "██████████████",
        " ████████████ ",
        "  ██████████  ",
        "   ███  ███   ",
    ];

    for (row, line) in pixels.iter().enumerate() {
        for (col, ch) in line.chars().enumerate() {
            if ch == '█' {
                let _ = fb.set_pixel(x + col as u16, y + row as u16, BLACK);
            }
        }
    }
}

/// Measure the actual rendered width of text using font metrics
fn measure_text_width(font: &FontRef, size: f32, text: &str) -> u16 {
    use ab_glyph::{Font, ScaleFont};

    let scale = PxScale::from(size);
    let scaled_font = font.as_scaled(scale);

    let mut width = 0.0f32;
    for ch in text.chars() {
        let glyph_id = font.glyph_id(ch);
        width += scaled_font.h_advance(glyph_id);
    }

    width as u16
}

/// Draw text onto the framebuffer using ab_glyph
fn draw_text(fb: &mut Framebuffer, font: &FontRef, x: u16, y: u16, size: f32, text: &str) {
    use ab_glyph::{Font, ScaleFont};

    let scale = PxScale::from(size);
    let scaled_font = font.as_scaled(scale);

    let mut cursor_x = x as f32;

    for ch in text.chars() {
        let glyph_id = font.glyph_id(ch);
        let glyph = glyph_id.with_scale_and_position(scale, ab_glyph::point(cursor_x, y as f32));

        if let Some(outlined) = font.outline_glyph(glyph) {
            let bounds = outlined.px_bounds();
            outlined.draw(|gx, gy, coverage| {
                let px = (bounds.min.x as i32 + gx as i32) as u16;
                let py = (bounds.min.y as i32 + gy as i32) as u16;

                if px < fb.width() && py < fb.height() {
                    if coverage > 0.1 {
                        let existing = fb.get_pixel(px, py).unwrap_or(255);
                        let blended = ((existing as f32 * (1.0 - coverage)) + (0.0 * coverage)) as u8;
                        let _ = fb.set_pixel(px, py, blended);
                    }
                }
            });
        }

        cursor_x += scaled_font.h_advance(glyph_id);
    }
}

/// Wrap text to fit within a given character width
/// Greedy word wrap using real glyph advances rather than a character estimate.
fn wrap_text_measured(font: &FontRef, size: f32, text: &str, max_width: u16) -> Vec<String> {
    let mut lines = Vec::new();
    let mut current = String::new();
    for word in text.split_whitespace() {
        let candidate = if current.is_empty() { word.to_string() } else { format!("{} {}", current, word) };
        if current.is_empty() || measure_text_width(font, size, &candidate) <= max_width {
            current = candidate;
        } else {
            lines.push(std::mem::take(&mut current));
            current = word.to_string();
        }
    }
    if !current.is_empty() {
        lines.push(current);
    }
    lines
}

#[allow(dead_code)]
fn wrap_text(text: &str, max_width: usize) -> Vec<String> {
    let mut lines = Vec::new();
    let mut current_line = String::new();

    for word in text.split_whitespace() {
        if current_line.is_empty() {
            current_line = word.to_string();
        } else if current_line.len() + 1 + word.len() <= max_width {
            current_line.push(' ');
            current_line.push_str(word);
        } else {
            lines.push(current_line);
            current_line = word.to_string();
        }
    }

    if !current_line.is_empty() {
        lines.push(current_line);
    }

    lines
}

/// Draw a weather icon based on the weather description
fn draw_weather_icon(fb: &mut Framebuffer, x: u16, y: u16, size: u16, description: &str) {
    let desc_lower = description.to_lowercase();

    if desc_lower.contains("thunder") || desc_lower.contains("storm") {
        draw_icon_thunder(fb, x, y, size);
    } else if desc_lower.contains("snow") || desc_lower.contains("sleet") || desc_lower.contains("ice") {
        draw_icon_snow(fb, x, y, size);
    } else if desc_lower.contains("rain") || desc_lower.contains("drizzle") || desc_lower.contains("shower") {
        draw_icon_rain(fb, x, y, size);
    } else if desc_lower.contains("cloud") || desc_lower.contains("overcast") {
        if desc_lower.contains("partly") || desc_lower.contains("partial") {
            draw_icon_partly_cloudy(fb, x, y, size);
        } else {
            draw_icon_cloudy(fb, x, y, size);
        }
    } else if desc_lower.contains("fog") || desc_lower.contains("mist") || desc_lower.contains("haze") {
        draw_icon_fog(fb, x, y, size);
    } else if desc_lower.contains("sun") || desc_lower.contains("clear") {
        draw_icon_sunny(fb, x, y, size);
    } else {
        draw_icon_partly_cloudy(fb, x, y, size);
    }
}

fn draw_icon_sunny(fb: &mut Framebuffer, x: u16, y: u16, size: u16) {
    let cx = x + size / 2;
    let cy = y + size / 2;
    let radius = size / 4;
    let ray_len = size / 4;

    fb.draw_circle(cx, cy, radius, BLACK, true);

    let ray_start = radius + 4;
    let ray_end = ray_start + ray_len;

    for i in 0..8 {
        let angle = (i as f32) * std::f32::consts::PI / 4.0;
        let x1 = cx as f32 + angle.cos() * ray_start as f32;
        let y1 = cy as f32 + angle.sin() * ray_start as f32;
        let x2 = cx as f32 + angle.cos() * ray_end as f32;
        let y2 = cy as f32 + angle.sin() * ray_end as f32;
        fb.draw_line(x1 as u16, y1 as u16, x2 as u16, y2 as u16, BLACK);
    }
}

fn draw_icon_cloudy(fb: &mut Framebuffer, x: u16, y: u16, size: u16) {
    draw_cloud(fb, x, y + size / 4, size, size / 2);
}

fn draw_icon_partly_cloudy(fb: &mut Framebuffer, x: u16, y: u16, size: u16) {
    let sun_size = size * 2 / 3;
    let sun_cx = x + size - sun_size / 2;
    let sun_cy = y + sun_size / 2;
    let sun_radius = sun_size / 4;

    fb.draw_circle(sun_cx, sun_cy, sun_radius, BLACK, true);

    let ray_start = sun_radius + 3;
    let ray_end = ray_start + sun_size / 5;
    for i in [0, 1, 7] {
        let angle = (i as f32) * std::f32::consts::PI / 4.0;
        let x1 = sun_cx as f32 + angle.cos() * ray_start as f32;
        let y1 = sun_cy as f32 + angle.sin() * ray_start as f32;
        let x2 = sun_cx as f32 + angle.cos() * ray_end as f32;
        let y2 = sun_cy as f32 + angle.sin() * ray_end as f32;
        fb.draw_line(x1 as u16, y1 as u16, x2 as u16, y2 as u16, BLACK);
    }

    draw_cloud_filled(fb, x, y + size / 3, size * 3 / 4, size / 2);
}

fn draw_icon_rain(fb: &mut Framebuffer, x: u16, y: u16, size: u16) {
    draw_cloud(fb, x, y, size, size / 3);

    let drop_y_start = y + size / 3 + 8;
    let drop_len = size / 5;

    for i in 0..4 {
        let drop_x = x + size / 5 + (i * size / 5);
        fb.draw_line(drop_x, drop_y_start, drop_x - 3, drop_y_start + drop_len, BLACK);
    }
}

fn draw_icon_snow(fb: &mut Framebuffer, x: u16, y: u16, size: u16) {
    draw_cloud(fb, x, y, size, size / 3);

    let flake_y = y + size / 3 + 12;

    for i in 0..3 {
        let flake_x = x + size / 4 + (i * size / 4);
        let r = 4u16;
        fb.draw_line(flake_x - r, flake_y, flake_x + r, flake_y, BLACK);
        fb.draw_line(flake_x, flake_y - r, flake_x, flake_y + r, BLACK);
    }
}

fn draw_icon_thunder(fb: &mut Framebuffer, x: u16, y: u16, size: u16) {
    draw_cloud(fb, x, y, size, size / 3);

    let bolt_x = x + size / 2;
    let bolt_y = y + size / 3 + 5;
    let bolt_h = size / 2;

    fb.draw_line(bolt_x, bolt_y, bolt_x - 8, bolt_y + bolt_h / 3, BLACK);
    fb.draw_line(bolt_x - 8, bolt_y + bolt_h / 3, bolt_x + 4, bolt_y + bolt_h / 3, BLACK);
    fb.draw_line(bolt_x + 4, bolt_y + bolt_h / 3, bolt_x - 6, bolt_y + bolt_h, BLACK);
}

fn draw_icon_fog(fb: &mut Framebuffer, x: u16, y: u16, size: u16) {
    let line_gap = size / 5;
    let line_start = x + 5;
    let line_end = x + size - 5;

    for i in 0..4 {
        let line_y = y + size / 4 + (i * line_gap);
        let offset = if i % 2 == 0 { 0 } else { 8 };
        fb.draw_line(line_start + offset, line_y, line_end - offset, line_y, BLACK);
    }
}

fn draw_cloud(fb: &mut Framebuffer, x: u16, y: u16, width: u16, height: u16) {
    let r1 = height / 2;
    let r2 = height * 2 / 5;
    let cy = y + height / 2 + r1 / 3;

    fb.draw_circle(x + width / 4, cy, r2, BLACK, false);
    fb.draw_circle(x + width / 2, cy - r1 / 3, r1, BLACK, false);
    fb.draw_circle(x + width * 3 / 4, cy, r2, BLACK, false);
    fb.draw_line(x + width / 4 - r2, cy + 2, x + width * 3 / 4 + r2, cy + 2, BLACK);
}

fn draw_cloud_filled(fb: &mut Framebuffer, x: u16, y: u16, width: u16, height: u16) {
    let r1 = height / 2;
    let r2 = height * 2 / 5;
    let cy = y + height / 2 + r1 / 3;

    fb.draw_circle(x + width / 4, cy, r2, WHITE, true);
    fb.draw_circle(x + width / 2, cy - r1 / 3, r1, WHITE, true);
    fb.draw_circle(x + width * 3 / 4, cy, r2, WHITE, true);

    fb.draw_circle(x + width / 4, cy, r2, BLACK, false);
    fb.draw_circle(x + width / 2, cy - r1 / 3, r1, BLACK, false);
    fb.draw_circle(x + width * 3 / 4, cy, r2, BLACK, false);
    fb.draw_line(x + width / 4 - r2, cy + 2, x + width * 3 / 4 + r2, cy + 2, BLACK);
}
