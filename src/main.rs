//! E-Paper Dashboard
//!
//! Renders a Classic-Mac style page with the date, today's calendar events,
//! the weather and a quote, saves it as a PNG, and sets it as the Sway
//! wallpaper. The e-ink panel itself is driven by paper-tty, which captures
//! the Sway output; the dashboard is simply what the shelf shows whenever no
//! window is open.
//!
//! Usage:
//!   epaper-dashboard [--config PATH] [--size WxH] [--out PATH] [--no-apply]
//!                    [--tomorrow | YYYY-MM-DD]

mod calendar;
mod config;
mod quotes;
mod render;
mod weather;

use anyhow::{bail, Context, Result};
use chrono::{Duration, Local, NaiveDate};
use std::env;
use std::path::PathBuf;
use std::process::Command;

struct Args {
    config: String,
    size: Option<(u16, u16)>,
    out: Option<PathBuf>,
    apply: Option<bool>,
    date: Option<NaiveDate>,
}

fn parse_args() -> Result<Args> {
    let mut args = Args { config: "config.toml".into(), size: None, out: None, apply: None, date: None };
    let mut it = env::args().skip(1);
    while let Some(a) = it.next() {
        match a.as_str() {
            "--config" => args.config = it.next().context("--config needs a path")?,
            "--size" => {
                let v = it.next().context("--size needs WxH")?;
                let (w, h) = v.split_once('x').context("--size must be WxH")?;
                args.size = Some((w.parse()?, h.parse()?));
            }
            "--out" => args.out = Some(PathBuf::from(it.next().context("--out needs a path")?)),
            "--no-apply" => args.apply = Some(false),
            "--apply" => args.apply = Some(true),
            "--tomorrow" => args.date = Some(Local::now().date_naive() + Duration::days(1)),
            "-h" | "--help" => {
                println!("epaper-dashboard [--config PATH] [--size WxH] [--out PATH] [--no-apply] [--tomorrow | YYYY-MM-DD]");
                std::process::exit(0);
            }
            other => match NaiveDate::parse_from_str(other, "%Y-%m-%d") {
                Ok(d) => args.date = Some(d),
                Err(_) => bail!("unknown argument: {}", other),
            },
        }
    }
    Ok(args)
}

/// Find the running Sway's IPC socket for this user.
fn sway_socket() -> Option<PathBuf> {
    if let Ok(s) = env::var("SWAYSOCK") {
        return Some(PathBuf::from(s));
    }
    let runtime_dir = env::var("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from(format!("/run/user/{}", unsafe { getuid() })));
    let mut socks: Vec<_> = std::fs::read_dir(&runtime_dir)
        .ok()?
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.file_name()
                .and_then(|n| n.to_str())
                .map(|n| n.starts_with("sway-ipc.") && n.ends_with(".sock"))
                .unwrap_or(false)
        })
        .collect();
    socks.sort_by_key(|p| std::fs::metadata(p).and_then(|m| m.modified()).ok());
    socks.pop()
}

extern "C" {
    fn getuid() -> u32;
}

/// Ask Sway for the size of its first output.
fn sway_output_size(sock: &PathBuf) -> Result<(u16, u16)> {
    let out = Command::new("swaymsg")
        .args(["-s", sock.to_str().unwrap_or_default(), "-t", "get_outputs", "-r"])
        .output()
        .context("running swaymsg get_outputs")?;
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).context("parsing get_outputs")?;
    let o = v.get(0).context("no Sway outputs")?;
    let mode = o.get("current_mode").context("output has no current_mode")?;
    let w = mode["width"].as_u64().context("width")? as u16;
    let h = mode["height"].as_u64().context("height")? as u16;
    Ok((w, h))
}

fn set_sway_wallpaper(sock: &PathBuf, png: &PathBuf) -> Result<()> {
    let status = Command::new("swaymsg")
        .args([
            "-s",
            sock.to_str().unwrap_or_default(),
            "output",
            "*",
            "bg",
            png.to_str().context("png path")?,
            "fill",
        ])
        .status()
        .context("running swaymsg output bg")?;
    if !status.success() {
        bail!("swaymsg output bg failed with {}", status);
    }
    Ok(())
}

fn main() -> Result<()> {
    let args = parse_args()?;
    let config = config::load(&args.config)?;

    let sock = sway_socket();

    // Size: CLI > config > Sway output > 1040x785
    let (width, height) = match (args.size, config.output.width, config.output.height) {
        (Some(s), _, _) => s,
        (None, Some(w), Some(h)) => (w, h),
        _ => sock
            .as_ref()
            .and_then(|s| sway_output_size(s).ok())
            .unwrap_or((1040, 785)),
    };
    println!("Rendering {}x{}", width, height);

    // Each source fails soft: a shelf display should never be blank because
    // the network was down for one poll.
    let quote = quotes::get_random_quote(&config.quotes.file).unwrap_or_else(|e| {
        eprintln!("quotes: {}", e);
        String::new()
    });

    let events = match &config.caldav {
        Some(c) => calendar::get_todays_events(c, args.date).unwrap_or_else(|e| {
            eprintln!("calendar: {:#}", e);
            Vec::new()
        }),
        None => Vec::new(),
    };
    println!("Events: {}", events.len());

    let weather = config.weather.as_ref().and_then(|w| match weather::get_current(w) {
        Ok(w) => Some(w),
        Err(e) => {
            eprintln!("weather: {:#}", e);
            None
        }
    });

    let fb = render::dashboard(
        width,
        height,
        &quote,
        &events,
        weather.as_ref(),
        args.date,
        config.output.top_inset,
    )?;

    let out = args
        .out
        .or_else(|| config.output.png.as_ref().map(PathBuf::from))
        .unwrap_or_else(|| {
            let base = env::var("XDG_CACHE_HOME")
                .map(PathBuf::from)
                .unwrap_or_else(|_| PathBuf::from(env::var("HOME").unwrap_or_default()).join(".cache"));
            base.join("epaper-dashboard").join("dashboard.png")
        });
    if let Some(dir) = out.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let img = image::GrayImage::from_raw(width as u32, height as u32, fb.data().to_vec())
        .context("framebuffer size mismatch")?;
    // Write to a temp file and rename so swaybg never reads a half-written PNG.
    let tmp = out.with_extension("png.tmp");
    img.save_with_format(&tmp, image::ImageFormat::Png)?;
    std::fs::rename(&tmp, &out)?;
    println!("Wrote {}", out.display());

    if args.apply.unwrap_or(config.output.apply_to_sway) {
        match sock {
            Some(s) => {
                set_sway_wallpaper(&s, &out)?;
                println!("Set as Sway wallpaper");
            }
            None => eprintln!("No Sway socket found; wallpaper not set"),
        }
    }

    Ok(())
}
