# E-Paper Dashboard

A personal dashboard for e-paper displays with a classic Macintosh interface. Built in Rust for IT8951-based Waveshare e-paper displays.

## Features

- Classic Macintosh UI with menu bar and window chrome
- Calendar integration via CalDAV (iCloud, Google, etc.)
- Weather display with retro-style icons
- Daily quotes from your collection

## Hardware

- Raspberry Pi
- Waveshare e-paper display with IT8951 controller

## Setup

```bash
git clone https://github.com/kylephillipsau/epaper-dashboard.git
cd epaper-dashboard
cp config.example.toml config.toml
# Edit config.toml with your settings
./deploy.sh
```

## Configuration

See `config.example.toml` for all options:

- **CalDAV** - iCloud, Google Calendar, or any CalDAV server
- **Weather** - Free API key from [weatherapi.com](https://weatherapi.com)
- **Quotes** - One quote per line in `quotes.txt`

## License

MIT
