# E-Paper Dashboard

A personal dashboard with a Classic Macintosh look: today's date, calendar events
(CalDAV), the weather, and a quote. Written in Rust.

It renders a greyscale PNG and sets it as the **Sway wallpaper**. The e-ink panel itself
is driven by [paper-tty](https://github.com/kylephillipsau/paper-tty-rs), which mirrors a
headless Sway session onto an IT8951 display. So the dashboard is what the shelf shows
whenever no window is open; `Super+Enter` opens a terminal over it, and closing the
terminal brings the dashboard back. Nothing here touches the display hardware.

## How it fits together

```
timer (every 15 min)
  └─ epaper-dashboard ── CalDAV / weather / quotes ──► PNG ──► swaymsg output * bg
                                                                    │
                       Sway (headless) ◄────────────────────────────┘
                         │  wlr-screencopy
                       paper-tty ──► IT8951 ──► e-ink panel
```

- The dashboard runs as a **user** systemd timer inside the same session as Sway.
- Each data source fails soft: if the network is down, the page still renders with
  "Weather unavailable" / no events rather than leaving the shelf blank.
- The render size is taken from Sway's first output (1040×785 on the 9.7" panel with
  paper-tty's margins), so the page always fits the visible area.
- With `top_inset = 22`, waybar acts as the menu bar and the drawn one is skipped.

## Setup on the Pi

Prerequisites: a working paper-tty Sway session (see its README), Rust on the Pi, and
`libssl-dev` (`sudo apt install libssl-dev`).

```bash
# On your machine
git clone https://github.com/kylephillipsau/epaper-dashboard.git
cd epaper-dashboard
cp config.example.toml config.toml   # fill in CalDAV / weather; both optional
./deploy.sh --config --quotes --setup
```

`deploy.sh` rsyncs the source to the Pi (`SSH_HOST`, default `macclassic`), builds it
there, and with `--setup` installs and starts the user timer. Later deploys just need
`./deploy.sh`.

For the wallpaper to be visible, the Sway config should not launch a window at start.
In `/etc/paper-tty/sway-eink.conf` keep `exec waybar` but remove `exec foot` and
`exec swaylock`; `bindsym $mod+Return exec foot` stays for when you want a terminal.

For a mostly static page, paper-tty's default of DU for changes plus a GL16 cleanup a
second later is fine; the page settles into full greyscale after each refresh.

## Running by hand

```bash
epaper-dashboard                      # render + set wallpaper
epaper-dashboard --no-apply --out /tmp/preview.png --size 1040x785
epaper-dashboard --tomorrow           # preview tomorrow's schedule
epaper-dashboard 2026-12-25
```

## Service management

```bash
systemctl --user start epaper-dashboard          # refresh now
journalctl --user -u epaper-dashboard -f         # logs
systemctl --user list-timers epaper-dashboard.timer
systemctl --user disable --now epaper-dashboard.timer
```

## Configuration

See `config.example.toml`:

| Section | Keys | Notes |
|---|---|---|
| `[caldav]` | `url`, `username`, `password` | iCloud, Google, or any CalDAV server. Omit the section to skip. The day's time range is sent in UTC for the local day. |
| `[weather]` | `api_key`, `latitude`, `longitude` | [weatherapi.com](https://weatherapi.com); free tier is plenty for a 15-minute timer. Omit to skip. |
| `[quotes]` | `file` | One quote per line: `"Quote text" - Author`. A random one each render. |
| `[output]` | `png`, `width`, `height`, `apply_to_sway`, `top_inset` | All optional; defaults render at the Sway output size to `~/.cache/epaper-dashboard/dashboard.png`. |

## License

MIT
