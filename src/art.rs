//! Artworks: the curated list in art.toml, and a cache of processed images.
//!
//! Each image is downloaded once from the Cleveland Museum of Art's open-access
//! CDN, turned grey, contrast-stretched and shrunk, and kept as a PNG. Writes go
//! to a temporary file and are renamed into place, and the cache is held under a
//! size cap: it lives on an SD card.

use anyhow::{bail, Context, Result};
use image::{imageops, GrayImage};
use serde::Deserialize;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

#[derive(Debug, Clone, Deserialize, PartialEq)]
pub struct Artwork {
    pub id: u64,
    pub title: String,
    pub artist: String,
    #[serde(default)]
    pub date: String,
    #[serde(default)]
    pub technique: String,
    pub url: String,
}

impl Artwork {
    /// The title without the series it belongs to, for the title bar and caption:
    /// "Rain Below the Mountain (from the series Thirty-six Views of Mt. Fuji)"
    /// becomes "Rain Below the Mountain".
    pub fn short_title(&self) -> String {
        let mut t = self.title.clone();
        if let Some(i) = t.find(" (") {
            let rest = &t[i..];
            if rest.contains("series") || rest.contains("from ") || rest.contains("number") {
                t.truncate(i);
            }
        }
        for cut in [", from the series", ", from ", " from the series"] {
            if let Some(i) = t.find(cut) {
                t.truncate(i);
            }
        }
        t.split_whitespace().collect::<Vec<_>>().join(" ")
    }
}

#[derive(Deserialize)]
struct ArtFile {
    art: Vec<Artwork>,
}

/// Largest side kept in the cache: the art window is never wider than ~520 px or
/// taller than ~500 px, so this leaves room without wasting the card.
const MAX_SIDE: u32 = 640;

pub fn load_list(path: &str) -> Result<Vec<Artwork>> {
    let s = fs::read_to_string(path).with_context(|| format!("reading {}", path))?;
    Ok(toml::from_str::<ArtFile>(&s).with_context(|| format!("parsing {}", path))?.art)
}

pub fn cache_path(cache_dir: &Path, id: u64) -> PathBuf {
    cache_dir.join("art").join(format!("{}.png", id))
}

pub fn is_cached(cache_dir: &Path, id: u64) -> bool {
    cache_path(cache_dir, id).is_file()
}

/// Make sure the artwork is in the cache, downloading it if need be.
pub fn ensure(cache_dir: &Path, art: &Artwork) -> Result<PathBuf> {
    let path = cache_path(cache_dir, art.id);
    if path.is_file() {
        return Ok(path);
    }
    let client = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(60))
        .user_agent("epaper-dashboard")
        .build()?;
    let r = client.get(&art.url).send().with_context(|| format!("downloading artwork {}", art.id))?;
    if !r.status().is_success() {
        bail!("downloading artwork {}: {}", art.id, r.status());
    }
    let bytes = r.bytes()?;
    let img = image::load_from_memory(&bytes).with_context(|| format!("decoding artwork {}", art.id))?;
    let grey = prepare(img.to_luma8());
    fs::create_dir_all(path.parent().unwrap())?;
    let tmp = path.with_extension("png.tmp");
    grey.save_with_format(&tmp, image::ImageFormat::Png)?;
    fs::rename(&tmp, &path)?;
    Ok(path)
}

pub fn load(path: &Path) -> Result<GrayImage> {
    Ok(image::open(path).with_context(|| format!("opening {}", path.display()))?.to_luma8())
}

/// Stretch the contrast (paper is rarely white, ink rarely black) and shrink.
pub fn prepare(img: GrayImage) -> GrayImage {
    let img = autocontrast(img, 0.005);
    let (w, h) = img.dimensions();
    if w.max(h) <= MAX_SIDE {
        return img;
    }
    let s = MAX_SIDE as f32 / w.max(h) as f32;
    imageops::resize(&img, (w as f32 * s).round() as u32, (h as f32 * s).round() as u32, imageops::FilterType::Lanczos3)
}

fn autocontrast(mut img: GrayImage, cut: f64) -> GrayImage {
    let mut hist = [0u64; 256];
    for p in img.pixels() {
        hist[p[0] as usize] += 1;
    }
    let total: u64 = hist.iter().sum();
    let skip = (total as f64 * cut) as u64;
    let (mut lo, mut acc) = (0usize, 0u64);
    while lo < 255 && acc + hist[lo] <= skip {
        acc += hist[lo];
        lo += 1;
    }
    let (mut hi, mut acc) = (255usize, 0u64);
    while hi > 0 && acc + hist[hi] <= skip {
        acc += hist[hi];
        hi -= 1;
    }
    if hi <= lo {
        return img;
    }
    let scale = 255.0 / (hi - lo) as f32;
    for p in img.pixels_mut() {
        p[0] = ((p[0] as f32 - lo as f32) * scale).clamp(0.0, 255.0) as u8;
    }
    img
}

/// Delete the least recently used images until the cache fits under `max_bytes`,
/// never touching the ones in `keep`.
pub fn prune(cache_dir: &Path, max_bytes: u64, keep: &[u64]) -> Result<()> {
    let dir = cache_dir.join("art");
    let Ok(entries) = fs::read_dir(&dir) else { return Ok(()) };
    let mut files: Vec<(PathBuf, u64, std::time::SystemTime)> = entries
        .flatten()
        .filter_map(|e| {
            let m = e.metadata().ok()?;
            let p = e.path();
            (p.extension()? == "png").then(|| (p, m.len(), m.modified().unwrap_or(std::time::UNIX_EPOCH)))
        })
        .collect();
    let mut total: u64 = files.iter().map(|f| f.1).sum();
    files.sort_by_key(|f| f.2);
    for (p, len, _) in files {
        if total <= max_bytes {
            break;
        }
        let id = p.file_stem().and_then(|s| s.to_str()).and_then(|s| s.parse::<u64>().ok());
        if id.is_some_and(|id| keep.contains(&id)) {
            continue;
        }
        fs::remove_file(&p)?;
        total -= len;
    }
    Ok(())
}

/// Cached artworks that are still on the list, for when the network is down.
pub fn cached_on_list<'a>(cache_dir: &Path, list: &'a [Artwork]) -> Vec<&'a Artwork> {
    list.iter().filter(|a| is_cached(cache_dir, a.id)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn list_parses() {
        let l = load_list("art.toml").unwrap();
        assert!(l.len() > 50);
        assert!(l.iter().all(|a| a.url.starts_with("https://openaccess-cdn.clevelandart.org/")));
    }

    #[test]
    fn short_titles() {
        let a = |t: &str| Artwork { id: 1, title: t.into(), artist: String::new(), date: String::new(), technique: String::new(), url: String::new() };
        assert_eq!(a("Rain Below the Mountain (from the series Thirty-six Views of Mt. Fuji)").short_title(), "Rain Below the Mountain");
        assert_eq!(a("South Wind, Clear Sky, from Thirty-Six Views of Mount Fuji").short_title(), "South Wind, Clear Sky");
        assert_eq!(a("Views:  The Canal Lock at Dolo").short_title(), "Views: The Canal Lock at Dolo");
        assert_eq!(a("Melencolia I").short_title(), "Melencolia I");
    }

    #[test]
    fn autocontrast_stretches() {
        let img = GrayImage::from_fn(10, 10, |x, _| image::Luma([100 + x as u8 * 5]));
        let out = autocontrast(img, 0.0);
        assert_eq!(out.get_pixel(0, 0)[0], 0);
        assert_eq!(out.get_pixel(9, 0)[0], 255);
    }

    #[test]
    fn prune_keeps_under_cap_and_spares_keep() {
        let dir = std::env::temp_dir().join(format!("epd-prune-{}", std::process::id()));
        let art = dir.join("art");
        fs::create_dir_all(&art).unwrap();
        for id in 1..=4u64 {
            fs::write(art.join(format!("{}.png", id)), vec![0u8; 1000]).unwrap();
            std::thread::sleep(Duration::from_millis(20));
        }
        prune(&dir, 2500, &[1]).unwrap();
        let left: Vec<_> = (1..=4u64).filter(|id| is_cached(&dir, *id)).collect();
        assert_eq!(left, vec![1, 4]);
        fs::remove_dir_all(&dir).unwrap();
    }
}
