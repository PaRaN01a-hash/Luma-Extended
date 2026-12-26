# Luma Extended

An experimental community fork of [Luma](https://github.com/funnymataleao/luma-webos-launcher) for LG webOS. Original Luma contributors retain copyright under the included MIT license. Not affiliated with LG, Luma, Nuvio, HyperHDR or WLED.

## What's different

- Live HDMI preview and expanded six-column widget layout.
- Ambilight brightness and screen-sync controls for local HyperHDR.
- System widget showing available RAM, CPU usage and uptime.
- Nuvio Continue Watching and Saved Library stacks with configurable playback: native webOS Nuvio, Android ADB + HDMI, HDMI only, or another installed webOS app.
- Custom photo wallpapers: scan a QR code, preview and upload a photo from your phone. [Instructions](docs/custom-wallpapers.md).
- Independent app ID: com.lunaextended.launcher.

**Experimental community preview.** Version 2.2.170 launched successfully on the maintainer’s LG OLED BX (webOS 5). The renamed build still needs hardware regression testing, including memory usage and HDMI handover. Leave your original launcher installed and do not enable default-launcher takeover.

[Nuvio setup and privacy notes](docs/nuvio-setup.md) · [Build notes](development.md) · [Original project](https://github.com/funnymataleao/luma-webos-launcher)

## Upstream documentation

The following original Luma screenshots and feature descriptions are included for reference; they do not depict every feature of Luma Extended.

# Luma: LG webOS TV Launcher

**A fast, remote-first launcher and home screen for LG webOS TVs, with an Apple TV feel.**

Luma replaces the cluttered LG Home with one calm screen: your favorite apps, live video wallpapers, widgets, your Jellyfin library, your PC games over Moonlight and your Home Assistant devices. It's a native Rust app drawn with OpenGL ES, so it stays smooth on TV hardware.

Free and open source (MIT). Fork it, change it, ship it.

<a href="https://github.com/funnymataleao/luma-webos-launcher/releases/download/v2.2.160/Luma-promo.mp4"><img src="docs/promo-preview.webp" width="100%" alt="Luma promo video"></a>

▶ [Watch the full promo video (1 min)](https://github.com/funnymataleao/luma-webos-launcher/releases/download/v2.2.160/Luma-promo.mp4)

![Home](docs/screenshots/home.jpg)

## Features

**Home**

- Favorite apps row and "stacks": rows of content from Jellyfin, Moonlight and more, each capped at 20 cards with a **View Library** page behind it.
- Live video wallpapers: Apple and Amazon aerials, played in hardware. Pick whole collections or single clips.
- Frosted-glass UI with one accent gradient, adjustable colors, heading and text fonts, and UI resolution (Auto / 4K / 1440p / 1080p).
- A headline that comments on the weather, plus a clock and date.

**Widgets**

- Weather (Open-Meteo, no API key), with hourly and 10-day forecasts.
- Crypto prices with charts (Binance, Coinbase, Kraken and others; public endpoints only).
- HDMI input preview and Home Assistant status line.
- Small, medium, large and text-line sizes, laid out on a grid.

**Movies, series and music (Jellyfin, Plex)**

- Sign in with a code or a QR code on your phone: no typing with the remote.
- Movie and series pages with backdrop, cast, seasons, episodes and "More like this".
- A built-in HTML5 player (`com.lunaextended.launcher.player`) with audio and subtitle track selection, quality and seek previews. Playback progress syncs back to your server.
- Music: albums, songs and a now-playing screen.
- Plex support is new and less tested than Jellyfin.

**Games (Moonlight)**

- Your Steam library from a PC running Sunshine or Apollo, shown as a stack with Steam artwork.
- Game pages work like movie pages. **Play** opens the stream in Moonlight.

**Smart Home (Home Assistant)**

- Pair by scanning a QR code with your phone. Your token never has to be typed on the TV.
- Status chips (climate, alarm, lights, doors), scenes, live cameras and device tiles you can toggle with the remote.
- Hide any camera or device from the TV.

**Remote and pointer**

- Built for the D-pad: Back always steps one level out.
- The Magic Remote pointer works everywhere, including drag-to-scroll.

## Screenshots

### Home and apps

<table>
  <tr>
    <td width="50%"><img src="docs/screenshots/home-2.jpg" alt="Home with widgets"></td>
    <td width="50%"><img src="docs/screenshots/home-3.jpg" alt="Home, morning mist wallpaper"></td>
  </tr>
  <tr>
    <td width="50%"><img src="docs/screenshots/home-jellyfin.jpg" alt="Jellyfin rows on Home"></td>
    <td width="50%"><img src="docs/screenshots/apps.jpg" alt="All apps"></td>
  </tr>
</table>

### Movies, series and music

<table>
  <tr>
    <td width="50%"><img src="docs/screenshots/movie.jpg" alt="Movie page"></td>
    <td width="50%"><img src="docs/screenshots/series.jpg" alt="Series page with episodes"></td>
  </tr>
  <tr>
    <td width="50%"><img src="docs/screenshots/music.jpg" alt="Now playing"></td>
    <td width="50%"><img src="docs/screenshots/album.jpg" alt="Album"></td>
  </tr>
</table>

### Games (Moonlight)

<table>
  <tr>
    <td width="50%"><img src="docs/screenshots/game.jpg" alt="007 First Light"></td>
    <td width="50%"><img src="docs/screenshots/game-2.jpg" alt="Cyberpunk 2077"></td>
  </tr>
</table>

### Smart Home

<table>
  <tr>
    <td width="50%"><img src="docs/screenshots/smart-home.jpg" alt="Smart Home tab with cameras"></td>
    <td width="50%"><img src="docs/screenshots/settings-smart-home.jpg" alt="Home Assistant settings"></td>
  </tr>
</table>

### Widgets

<table>
  <tr>
    <td width="50%"><img src="docs/screenshots/weather.jpg" alt="Weather"></td>
    <td width="50%"><img src="docs/screenshots/crypto.jpg" alt="Crypto"></td>
  </tr>
</table>

### Settings

<table>
  <tr>
    <td width="50%"><img src="docs/screenshots/settings-general.jpg" alt="General: language, clock, motion"></td>
    <td width="50%"><img src="docs/screenshots/wallpaper-sources.jpg" alt="Wallpaper sources"></td>
  </tr>
  <tr>
    <td width="50%"><img src="docs/screenshots/wallpapers.jpg" alt="Pick wallpaper clips"></td>
    <td width="50%"><img src="docs/screenshots/settings-appearance.jpg" alt="Appearance"></td>
  </tr>
  <tr>
    <td width="50%"><img src="docs/screenshots/appearance-colors.jpg" alt="Accent colors"></td>
    <td width="50%"><img src="docs/screenshots/settings-stacks.jpg" alt="Stacks"></td>
  </tr>
  <tr>
    <td width="50%"><img src="docs/screenshots/settings-inputs.jpg" alt="HDMI inputs"></td>
    <td width="50%"><img src="docs/screenshots/settings-system.jpg" alt="System and root features"></td>
  </tr>
</table>

## Support Luma

Luma is built and maintained by one person in their free time. It's free and will stay free. Donations decide how much time goes into it: they keep updates coming, pay for test hardware and move the roadmap forward (Plex, more TV models, new widgets). If Luma makes your TV better, a coffee helps keep it alive.

Made by [Denis Efremov](https://denisefremov.com), an interface designer with 16+ years of experience and the maker of Luma and Rift, two free open-source launchers. Read the design story in the [Luma case study](https://denisefremov.com/work/luma.html).

- ☕ **Ko-fi:** [ko-fi.com/dennis_oizo](https://ko-fi.com/dennis_oizo)
- 🍵 **Buy Me a Coffee:** [buymeacoffee.com/denisefremov](https://buymeacoffee.com/denisefremov)
- 💖 **GitHub Sponsors:** [github.com/sponsors/funnymataleao](https://github.com/sponsors/funnymataleao)
- 🪙 **USDT (TRC20):** `TKPVRy9oYjLsbQMtbDzvkXDu73mg7tLN5u`

## Root features

Root can improve HDMI detection and app inventory on supported TVs. System takeover, wake/autostart changes and automatic gamepad watchers are disabled in this preview to avoid interfering with an existing Luma installation or LG Home.

## Install (experimental builds only)

Use the experimental IPKs on this repository’s [Releases](../../releases) page when available. The upstream Homebrew repository installs the original Luma, not this fork. No Homebrew feed is currently offered.

The locally built package is named com.lunaextended.launcher_2.2.174_arm.ipk. Install a validated test build manually using [webOS Dev Manager](https://github.com/webosbrew/dev-manager-desktop) or ares-install. Leave the original launcher and its autostart unchanged while testing. Companion player and aerial packages must match the fork's app IDs.

## Build from source

Requirements: Rust 1.88+, Node 22+, pnpm 10, SDL2 (for the desktop preview).

```sh
pnpm install --frozen-lockfile
pnpm sdk                     # downloads the webOS NDK and runtime into .build/
export WEBOS_NDK="$PWD/.build/toolchain/arm-webos-linux-gnueabi_sdk-buildroot"
pnpm run package             # → dist/*.ipk, sha256sums, repo.json
```

Desktop preview with sample data (no TV needed):

```sh
pnpm assets
pnpm dev
```

Tests: `pnpm test`. Lint and format: `pnpm check`, `pnpm format`. More in [development.md](development.md).

## Tech stack

| Part                | Built with                                                                                       |
| ------------------- | ------------------------------------------------------------------------------------------------ |
| Launcher            | Rust 2024, SDL2, OpenGL ES 2 with custom GLSL shaders                                            |
| Text and vector art | `owned_ttf_parser`, our own SVG → triangle compiler (`lyon` tessellation), signed-distance edges |
| Images              | `image` (PNG, JPEG, WebP), decoded off the render thread                                         |
| Networking          | `ureq` + `rustls`, `tungstenite` WebSocket (Home Assistant), `mdns-sd` and UDP discovery         |
| Moonlight pairing   | `rcgen`, `rsa`, `x509-parser`, AES (GameStream / Sunshine protocol)                              |
| QR codes            | `qrcode`                                                                                         |
| Video wallpapers    | webOS hardware media pipeline (C helpers in `native/`), HEVC and H.264                           |
| Player              | Separate web app: HTML5 video, HLS, vanilla JS                                                   |
| TV integration      | Luna service bus, Homebrew Channel elevated service                                              |
| Build tooling       | pnpm, Node, `sharp`, `@webos-tools/cli`, Nix flake, oxlint / oxfmt, Changesets                   |
| Data sources        | Open-Meteo, Jellyfin, Plex, Home Assistant, Steam store artwork, public crypto exchange APIs     |

## Privacy

- No telemetry, no accounts, no ads.
- Settings, favorites and tokens stay in a local JSON file on the TV.
- No API keys are built in. Sign-ins go through Quick Connect, Plex link codes or a QR code on your phone.
- Weather uses the location you choose, never IP geolocation.

## Fonts and assets

All bundled fonts are under the SIL Open Font License; each font ships with its `OFL.txt`. See [assets.md](assets.md) for wallpapers, icons and their licenses.
Brand logos belong to their owners. Luma is not affiliated with LG, Apple, Amazon, Valve, Jellyfin, Plex or Home Assistant.

## Credits

Luma started as a fork of **[ecklf/lg-luma](https://github.com/ecklf/lg-luma)** by ecklf and contributors. Thank you for the native renderer, the build pipeline and the original idea.

Also thanks to [webOS Homebrew](https://www.webosbrew.org/), [Moonlight](https://moonlight-stream.org/), [Sunshine](https://github.com/LizardByte/Sunshine) / [Apollo](https://github.com/ClassicOldSong/Apollo), [Jellyfin](https://jellyfin.org/) and [Home Assistant](https://www.home-assistant.io/).

## License

[MIT](license). Original copyright © 2026 Luma contributors.
