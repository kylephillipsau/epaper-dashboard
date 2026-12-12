//! The page: a Classic Macintosh desktop with an artwork and a quote side by side,
//! and a strip of the weather, the room and the sun along the bottom.

use ab_glyph::{Font, FontRef, PxScale, ScaleFont};
use anyhow::Result;
use chrono::NaiveDate;
use image::{imageops, GrayImage};
use it8951::graphics::Framebuffer;

use crate::art::Artwork;
use crate::quotes::Quote;
use crate::strip::Cell;

const SANS: &[u8] = include_bytes!("../fonts/DejaVuSans.ttf");
const SANS_BOLD: &[u8] = include_bytes!("../fonts/DejaVuSans-Bold.ttf");
const SERIF: &[u8] = include_bytes!("../fonts/DejaVuSerif.ttf");
const SERIF_ITALIC: &[u8] = include_bytes!("../fonts/DejaVuSerif-Italic.ttf");

const WHITE: u8 = 0xFF;
const BLACK: u8 = 0x00;
const DESKTOP: u8 = 0xC0;
const DESKTOP_DOT: u8 = 0xA8;

const MENU_BAR: i32 = 26;
const MARGIN: i32 = 16;
const GAP: i32 = 14;
const STRIP_H: i32 = 130;
const TITLE_BAR: i32 = 22;
/// The quote window never gets narrower than this, however wide the art.
const MIN_QUOTE_W: i32 = 440;

pub struct Page<'a> {
    pub date: NaiveDate,
    pub quote: Option<&'a Quote>,
    pub art: Option<(&'a Artwork, GrayImage)>,
    pub strip: [Cell; 3],
    /// Height of a real bar along the top (waybar); 0 draws our own menu bar.
    pub top_inset: u16,
}

struct Fonts {
    sans: FontRef<'static>,
    bold: FontRef<'static>,
    serif: FontRef<'static>,
    italic: FontRef<'static>,
}

pub fn page(width: u16, height: u16, p: &Page) -> Result<Framebuffer> {
    let f = Fonts {
        sans: FontRef::try_from_slice(SANS)?,
        bold: FontRef::try_from_slice(SANS_BOLD)?,
        serif: FontRef::try_from_slice(SERIF)?,
        italic: FontRef::try_from_slice(SERIF_ITALIC)?,
    };
    let (w, h) = (width as i32, height as i32);
    let mut fb = Framebuffer::new(width, height);
    fb.clear(DESKTOP);

    // Desktop pattern, the light 50% dither of System 7.
    let top = if p.top_inset > 0 { p.top_inset as i32 } else { MENU_BAR };
    for y in top..h {
        for x in ((y % 2)..w).step_by(2) {
            put(&mut fb, x, y, DESKTOP_DOT);
        }
    }
    rect(&mut fb, 0, 0, w, h, BLACK, false);
    rect(&mut fb, 1, 1, w - 2, h - 2, BLACK, false);

    let main_y = if p.top_inset > 0 {
        let inset = (p.top_inset as i32).min(h / 4);
        rect(&mut fb, 2, 2, w - 4, inset - 2, WHITE, true);
        hline(&mut fb, 0, w - 1, inset, BLACK);
        inset + MARGIN
    } else {
        menu_bar(&mut fb, &f, w, p.date);
        MENU_BAR + MARGIN
    };

    let strip_y = h - MARGIN - 1 - STRIP_H;
    let main_h = strip_y - GAP - main_y;
    let full_w = w - 2 * MARGIN - 2;

    match &p.art {
        Some((art, img)) => {
            // The art window takes the picture's shape; the quote gets the rest.
            let inner_h = (main_h - TITLE_BAR - 2 - 34 - 36) as f32;
            let natural = inner_h * img.width() as f32 / img.height() as f32 + 40.0;
            let max_art = if p.quote.is_some() { full_w - GAP - MIN_QUOTE_W } else { full_w };
            let art_w = (natural as i32).clamp(380, max_art.max(380));
            let title = fit(&f.bold, 13.0, &art.short_title(), (art_w - 90) as f32);
            let content = window(&mut fb, &f, MARGIN, main_y, art_w, main_h, &title);
            art_block(&mut fb, &f, content, art, img);
            if let Some(q) = p.quote {
                let qx = MARGIN + art_w + GAP;
                let qw = full_w - art_w - GAP;
                let content = window(&mut fb, &f, qx, main_y, qw, main_h, q.author.as_deref().unwrap_or("Quote"));
                quote_block(&mut fb, &f, content, q, &[44.0, 40.0, 36.0, 32.0, 28.0, 26.0, 24.0, 22.0, 20.0]);
            }
        }
        None => {
            if let Some(q) = p.quote {
                let content = window(&mut fb, &f, MARGIN, main_y, full_w, main_h, q.author.as_deref().unwrap_or("Quote"));
                quote_block(&mut fb, &f, content, q, &[54.0, 48.0, 42.0, 38.0, 34.0, 30.0, 26.0, 24.0, 22.0]);
            }
        }
    }

    strip(&mut fb, &f, MARGIN, strip_y, full_w, STRIP_H, &p.strip);
    Ok(fb)
}

fn menu_bar(fb: &mut Framebuffer, f: &Fonts, w: i32, date: NaiveDate) {
    rect(fb, 2, 2, w - 4, MENU_BAR - 2, WHITE, true);
    hline(fb, 0, w - 1, MENU_BAR, BLACK);
    draw_apple_logo(fb, 14, 6);
    let mut x = 46.0;
    for m in ["File", "Edit", "View", "Special"] {
        text(fb, &f.sans, x as i32, 5, 15.0, m, BLACK);
        x += width(&f.sans, 15.0, m) + 26.0;
    }
    let d = date.format("%A %-d %B").to_string();
    let dw = width(&f.sans, 15.0, &d);
    text(fb, &f.sans, w - 16 - dw as i32, 5, 15.0, &d, BLACK);
}

/// A Classic Mac document window. Returns its content box (x, y, w, h).
fn window(fb: &mut Framebuffer, f: &Fonts, x: i32, y: i32, w: i32, h: i32, title: &str) -> (i32, i32, i32, i32) {
    rect(fb, x + 2, y + 2, w, h, BLACK, true); // shadow
    rect(fb, x, y, w, h, WHITE, true);
    rect(fb, x, y, w, h, BLACK, false);
    for i in 0..6 {
        let ly = y + 4 + i * 3;
        if ly < y + TITLE_BAR - 2 {
            hline(fb, x + 4, x + w - 5, ly, BLACK);
        }
    }
    rect(fb, x + 8, y + 5, 13, 13, WHITE, true);
    rect(fb, x + 8, y + 5, 13, 13, BLACK, false);
    hline(fb, x, x + w - 1, y + TITLE_BAR, BLACK);
    let tw = width(&f.bold, 13.0, title);
    let tx = x + ((w as f32 - tw) / 2.0) as i32;
    rect(fb, tx - 8, y + 2, tw as i32 + 17, TITLE_BAR - 3, WHITE, true);
    text(fb, &f.bold, tx, y + 3, 13.0, title, BLACK);
    (x + 1, y + TITLE_BAR + 1, w - 2, h - TITLE_BAR - 2)
}

fn art_block(fb: &mut Framebuffer, f: &Fonts, (x, y, w, h): (i32, i32, i32, i32), art: &Artwork, img: &GrayImage) {
    let cap_h = 34;
    let mat = 18;
    let (bw, bh) = ((w - 2 * mat) as f32, (h - cap_h - 2 * mat) as f32);
    let s = (bw / img.width() as f32).min(bh / img.height() as f32).min(1.5);
    let (tw, th) = ((img.width() as f32 * s).round() as u32, (img.height() as f32 * s).round() as u32);
    let scaled = imageops::resize(img, tw.max(1), th.max(1), imageops::FilterType::Lanczos3);
    let ax = x + (w - tw as i32) / 2;
    let ay = y + mat + ((bh as i32) - th as i32) / 2;
    dither_into(fb, &scaled, ax, ay);
    rect(fb, ax - 1, ay - 1, tw as i32 + 2, th as i32 + 2, 0x60, false);
    hline(fb, x + 12, x + w - 13, y + h - cap_h, 0x90);
    let title = art.short_title();
    let mut parts = vec![art.artist.as_str(), title.as_str()];
    if !art.date.is_empty() {
        parts.push(art.date.as_str());
    }
    let cap = fit(&f.sans, 14.0, &parts.join(" · "), (w - 24) as f32);
    let cw = width(&f.sans, 14.0, &cap);
    text(fb, &f.sans, x + ((w as f32 - cw) / 2.0) as i32, y + h - cap_h + 9, 14.0, &cap, 0x30);
}

fn quote_block(fb: &mut Framebuffer, f: &Fonts, (x, y, w, h): (i32, i32, i32, i32), q: &Quote, sizes: &[f32]) {
    let pad = if w > 600 { 48 } else { 36 };
    let maxw = (w - 2 * pad) as f32;
    let tail = if q.author.is_some() { 30 + 26 } else { 0 } + if q.source.is_some() { 22 } else { 0 };
    let mut chosen = None;
    for &s in sizes {
        let lines = balanced_wrap(&f.serif, s, &q.text, maxw);
        let lh = (s * 1.32) as i32;
        let total = lh * lines.len() as i32 + tail;
        let widest = lines.iter().map(|l| width(&f.serif, s, l)).fold(0.0, f32::max);
        chosen = Some((s, lh, lines, total));
        if total <= h - 60 && widest <= maxw {
            break;
        }
    }
    let Some((s, lh, lines, total)) = chosen else { return };
    let top = y + (h - total).max(0) / 2;
    for (i, l) in lines.iter().enumerate() {
        let lw = width(&f.serif, s, l);
        text(fb, &f.serif, x + ((w as f32 - lw) / 2.0) as i32, top + i as i32 * lh, s, l, BLACK);
    }
    let mut ay = top + lh * lines.len() as i32 + 30;
    if let Some(a) = &q.author {
        let a = format!("— {}", a);
        let aw = width(&f.sans, 20.0, &a);
        text(fb, &f.sans, x + ((w as f32 - aw) / 2.0) as i32, ay, 20.0, &a, BLACK);
        ay += 28;
    }
    if let Some(src) = &q.source {
        let mut size = 17.0;
        while size > 12.0 && width(&f.italic, size, src) > (w - 24) as f32 {
            size -= 1.0;
        }
        let src = fit(&f.italic, size, src, (w - 24) as f32);
        let sw = width(&f.italic, size, &src);
        text(fb, &f.italic, x + ((w as f32 - sw) / 2.0) as i32, ay, size, &src, 0x40);
    }
}

fn strip(fb: &mut Framebuffer, f: &Fonts, x: i32, y: i32, w: i32, h: i32, cells: &[Cell; 3]) {
    let (bx, by, bw, bh) = window(fb, f, x, y, w, h, "Today");
    let cw = bw / 3;
    for i in 1..3 {
        vline(fb, bx + i * cw, by + 12, by + bh - 12, 0x80);
    }
    for (i, c) in cells.iter().enumerate() {
        let cx = bx + i as i32 * cw + 22;
        text(fb, &f.bold, cx, by + 10, 12.0, &c.label.to_uppercase(), 0x50);
        let mut vx = cx;
        if let Some(cond) = &c.icon {
            weather_icon(fb, cx - 2, by + 22, cond);
            vx = cx + 58;
        }
        text(fb, &f.sans, vx, by + 30, 34.0, &c.value, BLACK);
        let sub = fit(&f.sans, 16.0, &c.sub, (cw - 30) as f32);
        text(fb, &f.sans, cx, by + bh - 30, 16.0, &sub, BLACK);
    }
}

// ---- text ----

fn width(font: &FontRef, size: f32, s: &str) -> f32 {
    let sf = font.as_scaled(PxScale::from(size));
    let mut w = 0.0;
    let mut prev = None;
    for ch in s.chars() {
        let id = font.glyph_id(ch);
        if let Some(p) = prev {
            w += sf.kern(p, id);
        }
        w += sf.h_advance(id);
        prev = Some(id);
    }
    w
}

/// Draw `s` with its ascender line at `top`, blending toward `colour`.
fn text(fb: &mut Framebuffer, font: &FontRef, x: i32, top: i32, size: f32, s: &str, colour: u8) {
    let scale = PxScale::from(size);
    let sf = font.as_scaled(scale);
    let baseline = top as f32 + sf.ascent();
    let mut cx = x as f32;
    let mut prev = None;
    for ch in s.chars() {
        let id = font.glyph_id(ch);
        if let Some(p) = prev {
            cx += sf.kern(p, id);
        }
        let g = id.with_scale_and_position(scale, ab_glyph::point(cx, baseline));
        if let Some(o) = font.outline_glyph(g) {
            let b = o.px_bounds();
            o.draw(|gx, gy, c| {
                if c > 0.05 {
                    let (px, py) = (b.min.x as i32 + gx as i32, b.min.y as i32 + gy as i32);
                    if let Some(old) = get(fb, px, py) {
                        let v = old as f32 * (1.0 - c) + colour as f32 * c;
                        put(fb, px, py, v.round() as u8);
                    }
                }
            });
        }
        cx += sf.h_advance(id);
        prev = Some(id);
    }
}

/// Shorten `s` with an ellipsis until it fits.
fn fit(font: &FontRef, size: f32, s: &str, maxw: f32) -> String {
    if width(font, size, s) <= maxw {
        return s.to_string();
    }
    let mut chars: Vec<char> = s.chars().collect();
    while !chars.is_empty() {
        chars.pop();
        let t: String = chars.iter().collect::<String>().trim_end().to_string() + "…";
        if width(font, size, &t) <= maxw {
            return t;
        }
    }
    String::new()
}

fn wrap(font: &FontRef, size: f32, s: &str, maxw: f32) -> Vec<String> {
    let mut lines = Vec::new();
    let mut cur = String::new();
    for word in s.split_whitespace() {
        let cand = if cur.is_empty() { word.to_string() } else { format!("{} {}", cur, word) };
        if cur.is_empty() || width(font, size, &cand) <= maxw {
            cur = cand;
        } else {
            lines.push(std::mem::take(&mut cur));
            cur = word.to_string();
        }
    }
    if !cur.is_empty() {
        lines.push(cur);
    }
    lines
}

/// Wrap to the fewest lines, then narrow the measure while the line count holds,
/// so the lines come out even and no word is left on its own.
fn balanced_wrap(font: &FontRef, size: f32, s: &str, maxw: f32) -> Vec<String> {
    let n = wrap(font, size, s, maxw).len();
    let mut w = maxw;
    while w > 100.0 && wrap(font, size, s, w - 8.0).len() == n {
        w -= 8.0;
    }
    wrap(font, size, s, w)
}

// ---- pixels ----

fn get(fb: &Framebuffer, x: i32, y: i32) -> Option<u8> {
    if x < 0 || y < 0 || x >= fb.width() as i32 || y >= fb.height() as i32 {
        return None;
    }
    fb.get_pixel(x as u16, y as u16).ok()
}

fn put(fb: &mut Framebuffer, x: i32, y: i32, v: u8) {
    if x >= 0 && y >= 0 && x < fb.width() as i32 && y < fb.height() as i32 {
        let _ = fb.set_pixel(x as u16, y as u16, v);
    }
}

fn hline(fb: &mut Framebuffer, x0: i32, x1: i32, y: i32, v: u8) {
    for x in x0..=x1 {
        put(fb, x, y, v);
    }
}

fn vline(fb: &mut Framebuffer, x: i32, y0: i32, y1: i32, v: u8) {
    for y in y0..=y1 {
        put(fb, x, y, v);
    }
}

fn rect(fb: &mut Framebuffer, x: i32, y: i32, w: i32, h: i32, v: u8, filled: bool) {
    if w <= 0 || h <= 0 {
        return;
    }
    if filled {
        for yy in y..y + h {
            hline(fb, x, x + w - 1, yy, v);
        }
    } else {
        hline(fb, x, x + w - 1, y, v);
        hline(fb, x, x + w - 1, y + h - 1, v);
        vline(fb, x, y, y + h - 1, v);
        vline(fb, x + w - 1, y, y + h - 1, v);
    }
}

/// Floyd–Steinberg to the panel's 16 grey levels.
fn dither_into(fb: &mut Framebuffer, img: &GrayImage, ox: i32, oy: i32) {
    let (w, h) = (img.width() as usize, img.height() as usize);
    let mut buf: Vec<f32> = img.pixels().map(|p| p[0] as f32).collect();
    for y in 0..h {
        for x in 0..w {
            let i = y * w + x;
            let old = buf[i].clamp(0.0, 255.0);
            let new = (old / 17.0).round() * 17.0;
            let err = old - new;
            put(fb, ox + x as i32, oy + y as i32, new as u8);
            if x + 1 < w {
                buf[i + 1] += err * 7.0 / 16.0;
            }
            if y + 1 < h {
                if x > 0 {
                    buf[i + w - 1] += err * 3.0 / 16.0;
                }
                buf[i + w] += err * 5.0 / 16.0;
                if x + 1 < w {
                    buf[i + w + 1] += err / 16.0;
                }
            }
        }
    }
}

// ---- pictures ----

fn draw_apple_logo(fb: &mut Framebuffer, x: i32, y: i32) {
    const PIXELS: [&str; 15] = [
        "       ███    ", "      ███     ", "              ", "  ███   ███   ", " ███████████  ",
        "██████████████", "█████████████ ", "████████████  ", "████████████  ", "█████████████ ",
        "██████████████", "██████████████", " ████████████ ", "  ██████████  ", "   ███  ███   ",
    ];
    for (r, line) in PIXELS.iter().enumerate() {
        for (c, ch) in line.chars().enumerate() {
            if ch == '█' {
                put(fb, x + c as i32, y + r as i32, BLACK);
            }
        }
    }
}

const ICONS: &str = include_str!("icons.txt");

/// Draw a named icon from icons.txt at 2x: 48 x 48. Unknown names get the cloud.
fn weather_icon(fb: &mut Framebuffer, x: i32, y: i32, name: &str) {
    let rows = icon_rows(name).or_else(|| icon_rows("cloudy")).unwrap_or_default();
    for (r, row) in rows.iter().enumerate() {
        for (c, ch) in row.chars().enumerate() {
            let v = match ch {
                '#' => BLACK,
                '.' => WHITE,
                _ => continue,
            };
            let (px, py) = (x + 2 * c as i32, y + 2 * r as i32);
            for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                put(fb, px + dx, py + dy, v);
            }
        }
    }
}

fn icon_rows(name: &str) -> Option<Vec<&'static str>> {
    let header = format!("[{}]", name);
    let mut lines = ICONS.lines().skip_while(|l| l.trim() != header);
    lines.next()?;
    Some(lines.take(24).take_while(|l| !l.starts_with('[')).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_condition_has_an_icon() {
        // Home Assistant's weather conditions, plus the night variants strip.rs picks.
        for name in [
            "clear-night", "cloudy", "fog", "hail", "lightning", "lightning-rainy", "partlycloudy",
            "partlycloudy-night", "pouring", "rainy", "snowy", "snowy-rainy", "sunny", "windy",
            "windy-variant",
        ] {
            let rows = icon_rows(name).unwrap_or_else(|| panic!("no icon for {name}"));
            assert_eq!(rows.len(), 24, "{name} should be 24 rows");
            assert!(rows.iter().all(|r| r.chars().count() <= 24), "{name} is wider than 24");
        }
        assert!(icon_rows("no-such-icon").is_none());
    }
}
