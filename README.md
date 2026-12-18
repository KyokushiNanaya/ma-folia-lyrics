# ma-folia-lyrics

**ma-folia-lyrics** is a single-purpose, fullscreen lyric display for
[Music Assistant](https://www.music-assistant.io/), written in Rust with iced and wgpu.
Music continues to play through Music Assistant; a Raspberry Pi 4 (or a Linux desktop) running
this app follows one Music Assistant player and draws its timed lyrics and artwork over HDMI.

It is **read-only**: the app connects to Music Assistant's WebSocket API with a long-lived token,
reads one player's active queue and renders its lyrics. It does not play, queue, pause, seek or
change volume, and it contains no local music library, online music account, audio decoder, audio
output or local web server.

## Project status

The project is a native Rust lyric-display derivative of Folia, with its player and unrelated
features removed. Style fidelity is tracked per style in [`STYLE_TUNING.md`](STYLE_TUNING.md):

- **Original nine styles** — baseline native implementations:
  `classic`, `partita`, `still`, `tilt`, `claddagh`, `cadenza`, `nebbia`, `lumiere`, `monet`.
- **Faithful source ports** — `tune`, `cappella`, `fume`, `metaphor`.
- **Still being reworked** — `pendolo`, `hanabi`, `diorama`, `sonnet`, `tempera`, `machi` are
  native approximations at present.

Some upstream-only features are intentionally absent: audio-reactive analysis, uploaded image/emoji
pools, interactive camera controls, settings windows, per-song theme data, the shared bottom
subtitle/translation overlay, and modes outside this lyric-display scope. The app receives no audio
stream, so audio-dependent tuning options have no effect.

## Features

- **Nineteen lyric styles**, with per-style tuning options in the configuration file. See
  [`STYLE_TUNING.md`](STYLE_TUNING.md).
- **Synchronized lyrics** from Music Assistant, preferring its `lrc_lyrics` metadata. Ordinary LRC
  gives line-level timing and the app estimates word progress for animation; enhanced LRC word
  timestamps are respected when present.
- **Plain lyrics** shown as stationary, clearly labelled text. Missing or unsynchronized lyrics
  never advance on a guessed clock, and the app does not fetch lyrics from other services.
- **Artwork** from Music Assistant, the `midnight`, `daylight` and `transparent` themes, a lyric
  timing offset, render-quality selection and a frame-rate cap.
- **Desktop autostart support** for a Linux graphical session, including a Raspberry Pi 4
  appliance setup.

## Requirements

- **Music Assistant 2.10.16 or newer** at a reachable `ws://host:8095/ws` endpoint (or a TLS reverse
  proxy using `wss://`). A current release is recommended for upstream security fixes.
- A **long-lived Music Assistant access token** with access to the chosen player and permission to
  read its queue and track metadata. A restricted read-only account is preferable when supported.
- A **Linux desktop session** with X11 or Wayland. The Raspberry Pi 4 with a standard Mesa V3DV
  Vulkan driver is the intended appliance; desktop builds are useful for setup and development.
- For building from source: **Rust 1.99.1** (selected by `rust-toolchain.toml`) and the Linux build
  dependencies listed in [`USAGE.md`](USAGE.md#raspberry-pi-4-setup).

The app uses Music Assistant's ordinary WebSocket and authenticated image HTTP endpoints. Home
Assistant Ingress and Music Assistant remote-access WebRTC are not supported.

## Quick start

From a source checkout on Linux:

```bash
# 1. Build (install the build dependencies from USAGE.md first)
cargo build --release -p folia-app

# 2. Create the config and token
mkdir -p ~/.config/folia
cp config/folia.example.toml ~/.config/folia/config.toml
printf '%s\n' 'replace-with-long-lived-token' > ~/.config/folia/ma-token
chmod 600 ~/.config/folia/ma-token
```

Edit `~/.config/folia/config.toml` and set at least:

```toml
server_url = "ws://localhost:8095/ws"
player_id = "replace-with-output-of---list-players"
style = "fume"
theme = "midnight"
token_file = "ma-token"
```

Then list the Music Assistant players, validate the config, and run:

```bash
./target/release/folia --config ~/.config/folia/config.toml --list-players
./target/release/folia --config ~/.config/folia/config.toml --check-config
./target/release/folia --config ~/.config/folia/config.toml
```

Keep the token out of `config.toml`: use the `token_file` above or the `FOLIA_MA_TOKEN`
environment variable. On Linux the token file must not be readable by group or others.

For the full configuration reference, Raspberry Pi installation and autostart, theme details,
troubleshooting and performance notes, continue with [`USAGE.md`](USAGE.md).

## Documentation

| Document | Contents |
| --- | --- |
| [`USAGE.md`](USAGE.md) | Configuration, themes, token setup, Raspberry Pi 4 setup, autostart, screen states and troubleshooting |
| [`STYLE_TUNING.md`](STYLE_TUNING.md) | Style fidelity ledger and every style tuning option |
| [`DEVELOPMENT.md`](DEVELOPMENT.md) | Architecture, crate layout, development checks and target-hardware notes |
| [`CONTRIBUTING.md`](CONTRIBUTING.md) | Contribution boundaries, code rules and pull-request guidance |
| [`CREDITS.md`](CREDITS.md) | Upstream attribution, bundled assets and licensing details |

## License

The project as a whole is distributed under **GNU AGPL-3.0-only**; see [`LICENSE`](LICENSE).
Third-party components and bundled assets remain under their stated licenses; see
[`CREDITS.md`](CREDITS.md) for attribution and notices. When distributing binaries, include the
complete corresponding source and keep the upstream notices intact.
