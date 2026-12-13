# E-Paper Dashboard

A quiet page for the e-paper display in a Macintosh Classic II, drawn in the style of the
classic Mac desktop: a public-domain print and a quote side by side, with a strip below
showing the weather, the room temperature and the next sunrise or sunset. Written in Rust.

It renders a greyscale PNG and sets it as the **Sway wallpaper**. The e-ink panel itself
is driven by [paper-tty](https://github.com/kylephillipsau/paper-tty-rs), which mirrors a
headless Sway session onto an IT8951 display. Nothing here touches the display hardware.

## How it fits together

```
timer
  └─ epaper-dashboard ── Home Assistant / art / quotes ──► PNG ──► swaymsg output * bg
                                                                        │
                         Sway (headless) ◄──────────────────────────────┘
                           │  wlr-screencopy
                         paper-tty ──► IT8951 ──► e-ink panel
```

- **Art and quote** change once a day, at midnight. Both are drawn from a shuffled bag,
  so nothing repeats until everything has been shown. The next day's art is downloaded
  ahead of time, so a network outage at midnight keeps a picture on the page.
- **The strip** reads Home Assistant: the met.no forecast (now, today's high and when
  rain is due), the indoor temperature and air conditioner, and the sun. Temperatures
  only change on the page once they move a whole degree.
- **Mostly static.** The page is redrawn only when its pixels change, so the panel
  refreshes a few times an hour at most rather than every time the timer fires.
- **Fails soft.** If Home Assistant or the network is down, the page still renders,
  with "—" in place of missing values.
- The render size is taken from Sway's first output (1040×785 on the 9.7" panel with
  paper-tty's margins).

## Deployment

On `macclassic` the dashboard is deployed by the homelab Ansible repo: it clones this
repo at a pinned commit, builds with `cargo build --release --locked`, and installs a
user systemd timer in the same session as Sway. Keep `Cargo.lock` committed.

To run it elsewhere: a working paper-tty Sway session, Rust, and `libssl-dev`.

```bash
git clone https://github.com/kylephillipsau/epaper-dashboard.git
cd epaper-dashboard
cp config.example.toml config.toml   # add a Home Assistant token, or remove that section
cargo build --release
```

## Running by hand

```bash
epaper-dashboard                                   # render, set wallpaper, save state
epaper-dashboard --out /tmp/preview.png --size 1040x785
epaper-dashboard --out /tmp/p.png --quote 17 --art 108501
epaper-dashboard --out /tmp/p.png 2026-12-25       # as it would look on that day
```

Previews (`--out`, `--no-apply`, a date, `--quote` or `--art`) never change the saved
state or the cache.

## Configuration

See `config.example.toml`:

| Section | Keys | Notes |
|---|---|---|
| `[home_assistant]` | `token`, plus optional `url` and entity IDs | A long-lived token from a non-admin user. Omit the section to skip. |
| `[art]` | `file`, `cache_dir`, `max_mb` | `art.toml` lists the prints. Images come from the Cleveland Museum of Art's open-access collection (CC0). |
| `[quotes]` | `file` | One per line: `"Quote text" - Author`, optionally ` \| Source`. |
| `[output]` | `png`, `width`, `height`, `apply_to_sway`, `top_inset` | All optional. |

Every quote is checked word for word against its source: public-domain translations
for the classics, and the authors' own letters, speeches and essays for modern ones.
`python3 tools/quotes_check.py` downloads the sources listed in `tools/quote_sources.toml`
(cached in `~/.cache/epaper-dashboard/sources`) and fails on any quote that doesn't
match. Run it after editing `quotes.txt`.

Weather icons are 24×24 pixel art in `src/icons.txt`, built from the parts in
`tools/icons.py`. `tools/art_candidates.py` searches the museum's API for new prints.

Fonts are DejaVu (see `fonts/LICENSE`).

## License

MIT
