//! E-Paper Dashboard
//!
//! Renders a Classic-Mac style page, an artwork and a quote side by side with a
//! strip of the weather, the room and the sun beneath, saves it as a PNG and sets
//! it as the Sway wallpaper. The e-ink panel itself is driven by paper-tty, which
//! captures the Sway output.
//!
//! It runs every few minutes but only touches the file and the panel when the
//! picture has actually changed. A new quote and artwork come at midnight.
//!
//! Usage:
//!   epaper-dashboard [--config PATH] [--size WxH] [--out PATH] [--no-apply]
//!                    [--quote N] [--art ID] [YYYY-MM-DD]
//! Any of --out, --no-apply, --quote, --art or a date makes it a preview: the
//! rotation state is read but never advanced or saved.

mod art;
mod config;
mod ha;
mod quotes;
mod render;
mod state;
mod strip;

use anyhow::{bail, Context, Result};
use chrono::{Datelike, Local, NaiveDate};
use std::env;
use std::path::{Path, PathBuf};
use std::process::Command;

struct Args {
    config: String,
    size: Option<(u16, u16)>,
    out: Option<PathBuf>,
    apply: Option<bool>,
    date: Option<NaiveDate>,
    quote: Option<usize>,
    art: Option<u64>,
}

impl Args {
    fn is_preview(&self) -> bool {
        self.out.is_some() || self.apply == Some(false) || self.date.is_some() || self.quote.is_some() || self.art.is_some()
    }
}

const USAGE: &str = "epaper-dashboard [--config PATH] [--size WxH] [--out PATH] [--no-apply] [--quote N] [--art ID] [YYYY-MM-DD]";

fn parse_args() -> Result<Args> {
    let mut a = Args { config: "config.toml".into(), size: None, out: None, apply: None, date: None, quote: None, art: None };
    let mut it = env::args().skip(1);
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "--config" => a.config = it.next().context("--config needs a path")?,
            "--size" => {
                let v = it.next().context("--size needs WxH")?;
                let (w, h) = v.split_once('x').context("--size must be WxH")?;
                a.size = Some((w.parse()?, h.parse()?));
            }
            "--out" => a.out = Some(PathBuf::from(it.next().context("--out needs a path")?)),
            "--no-apply" => a.apply = Some(false),
            "--apply" => a.apply = Some(true),
            "--quote" => a.quote = Some(it.next().context("--quote needs a number")?.parse().context("--quote N")?),
            "--art" => a.art = Some(it.next().context("--art needs an id")?.parse().context("--art ID")?),
            "-h" | "--help" => {
                println!("{}", USAGE);
                std::process::exit(0);
            }
            other => match NaiveDate::parse_from_str(other, "%Y-%m-%d") {
                Ok(d) => a.date = Some(d),
                Err(_) => bail!("unknown argument: {}\nusage: {}", other, USAGE),
            },
        }
    }
    Ok(a)
}

fn main() -> Result<()> {
    let args = parse_args()?;
    let config = config::load(&args.config)?;
    let cache = config.cache_dir();
    let preview = args.is_preview();
    let now = Local::now();
    let today = args.date.unwrap_or_else(|| now.date_naive());

    let sock = sway_socket();
    let (width, height) = match (args.size, config.output.width, config.output.height) {
        (Some(s), _, _) => s,
        (None, Some(w), Some(h)) => (w, h),
        _ => sock.as_ref().and_then(|s| sway_output_size(s).ok()).unwrap_or((1040, 785)),
    };

    // Everything below fails soft: the shelf should never go blank because one
    // source was down for one run.
    let quotes = quotes::load(&config.quotes.file).unwrap_or_else(|e| {
        eprintln!("quotes: {:#}", e);
        Vec::new()
    });
    let arts = art::load_list(&config.art.file).unwrap_or_else(|e| {
        eprintln!("art: {:#}", e);
        Vec::new()
    });

    let state_path = cache.join("state.json");
    let mut st = state::State::load(&state_path);
    let texts: Vec<String> = quotes.iter().map(|q| q.text.clone()).collect();
    let ids: Vec<u64> = arts.iter().map(|a| a.id).collect();
    st.choose(today, &texts, &ids);

    let quote = match args.quote {
        Some(n) => Some(quotes.get(n.saturating_sub(1)).context("--quote: no such quote")?),
        None => st.quote.as_ref().and_then(|t| quotes.iter().find(|q| &q.text == t)),
    };

    let art_id = args.art.or(st.art);
    let art = pick_art(&cache, &arts, art_id, today);

    let home = match &config.home_assistant {
        Some(c) => ha::fetch(c, now),
        None => ha::Home::default(),
    };
    let climate_name = config.home_assistant.as_ref().map(|c| c.climate_name.as_str()).unwrap_or("AC");
    let cells = strip::build(&home, climate_name, today, &mut st.shown);

    let page = render::Page { date: today, quote, art, strip: cells, top_inset: config.output.top_inset };
    let fb = render::page(width, height, &page)?;
    let img = image::GrayImage::from_raw(width as u32, height as u32, fb.data().to_vec()).context("framebuffer size mismatch")?;

    let out = args
        .out
        .clone()
        .or_else(|| config.output.png.as_ref().map(PathBuf::from))
        .unwrap_or_else(|| cache.join("dashboard.png"));
    let changed = !same_image(&out, &img);
    if changed {
        if let Some(dir) = out.parent() {
            std::fs::create_dir_all(dir)?;
        }
        // Write and rename, so swaybg never reads a half-written file.
        let tmp = out.with_extension("png.tmp");
        img.save_with_format(&tmp, image::ImageFormat::Png)?;
        std::fs::rename(&tmp, &out)?;
        println!("Wrote {}", out.display());
    } else {
        println!("Unchanged");
    }

    if args.apply.unwrap_or(config.output.apply_to_sway) && !(preview && args.apply != Some(true)) {
        match &sock {
            // Not fatal: the marker is only written on success, so the next run
            // applies it again, and today's picks still get saved below.
            Some(s) => {
                if let Err(e) = apply_wallpaper(s, &out, changed) {
                    eprintln!("wallpaper: {:#}; will retry next run", e);
                }
            }
            None => eprintln!("No Sway socket found; wallpaper not set"),
        }
    }

    if !preview {
        // Fetch tomorrow's artwork now, so a bad network morning still has one.
        if let Some(next) = st.next_art().and_then(|id| arts.iter().find(|a| a.id == id)) {
            if let Err(e) = art::ensure(&cache, next) {
                eprintln!("art: prefetch: {:#}", e);
            }
        }
        let keep: Vec<u64> = st.art.into_iter().chain(st.next_art()).collect();
        if let Err(e) = art::prune(&cache, config.art.max_mb * 1_000_000, &keep) {
            eprintln!("art: prune: {:#}", e);
        }
        if let Err(e) = st.save(&state_path) {
            eprintln!("state: {:#}", e);
        }
    }
    Ok(())
}

/// Today's artwork, downloading it if need be. Offline, fall back to one that is
/// already cached; with nothing cached, the quote takes the whole width.
fn pick_art<'a>(cache: &Path, arts: &'a [art::Artwork], id: Option<u64>, today: NaiveDate) -> Option<(&'a art::Artwork, image::GrayImage)> {
    let wanted = id.and_then(|id| arts.iter().find(|a| a.id == id));
    if let Some(a) = wanted {
        match art::ensure(cache, a).and_then(|p| art::load(&p)) {
            Ok(img) => return Some((a, img)),
            Err(e) => eprintln!("art: {:#}", e),
        }
    }
    let cached = art::cached_on_list(cache, arts);
    if cached.is_empty() {
        return None;
    }
    let a = cached[today.num_days_from_ce() as usize % cached.len()];
    art::load(&art::cache_path(cache, a.id)).ok().map(|img| (a, img))
}

fn same_image(path: &Path, img: &image::GrayImage) -> bool {
    match image::open(path) {
        Ok(old) => {
            let old = old.to_luma8();
            old.dimensions() == img.dimensions() && old.as_raw() == img.as_raw()
        }
        Err(_) => false,
    }
}

/// Set the wallpaper when the picture changed, or when this Sway hasn't been given
/// it yet (after a reboot or a session restart). A marker in the runtime directory,
/// which is cleared at boot, records which Sway was last given which file.
fn apply_wallpaper(sock: &Path, png: &Path, changed: bool) -> Result<()> {
    let marker = runtime_dir().join("epaper-dashboard.applied");
    let stamp = format!("{}\n{}\n", sock.display(), png.display());
    if !changed && std::fs::read_to_string(&marker).ok().as_deref() == Some(stamp.as_str()) {
        return Ok(());
    }
    // Sway's own `exec` can start us before its output is ready, so try a few times.
    let mut last = None;
    for attempt in 0..5 {
        if attempt > 0 {
            std::thread::sleep(std::time::Duration::from_secs(1));
        }
        let status = Command::new("swaymsg")
            .args(["-s", sock.to_str().unwrap_or_default(), "output", "*", "bg", png.to_str().context("png path")?, "fill"])
            .stdout(std::process::Stdio::null())
            .status()
            .context("running swaymsg output bg")?;
        if status.success() {
            last = None;
            break;
        }
        last = Some(status);
    }
    if let Some(status) = last {
        bail!("swaymsg output bg failed with {}", status);
    }
    let _ = std::fs::write(&marker, stamp);
    println!("Set as Sway wallpaper");
    Ok(())
}

fn runtime_dir() -> PathBuf {
    env::var("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from(format!("/run/user/{}", unsafe { getuid() })))
}

/// Find the running Sway's IPC socket for this user.
fn sway_socket() -> Option<PathBuf> {
    if let Ok(s) = env::var("SWAYSOCK") {
        return Some(PathBuf::from(s));
    }
    let mut socks: Vec<_> = std::fs::read_dir(runtime_dir())
        .ok()?
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.starts_with("sway-ipc.") && n.ends_with(".sock"))
        })
        .collect();
    socks.sort_by_key(|p| std::fs::metadata(p).and_then(|m| m.modified()).ok());
    socks.pop()
}

extern "C" {
    fn getuid() -> u32;
}

/// Ask Sway for the size of its first output.
fn sway_output_size(sock: &Path) -> Result<(u16, u16)> {
    let out = Command::new("swaymsg")
        .args(["-s", sock.to_str().unwrap_or_default(), "-t", "get_outputs", "-r"])
        .output()
        .context("running swaymsg get_outputs")?;
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).context("parsing get_outputs")?;
    let mode = v.get(0).context("no Sway outputs")?.get("current_mode").context("output has no current_mode")?;
    Ok((mode["width"].as_u64().context("width")? as u16, mode["height"].as_u64().context("height")? as u16))
}
