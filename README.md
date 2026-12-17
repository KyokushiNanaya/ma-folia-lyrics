# ma-folia-lyrics

**ma-folia-lyrics** is a single-purpose, fullscreen lyric display for Music Assistant. Music continues to play through
[Music Assistant](https://www.music-assistant.io/); a Raspberry Pi 4 (or any desktop machine)
running ma-folia-lyrics follows one Music Assistant player and draws its timed lyrics over HDMI.

ma-folia-lyrics **does not play, queue, pause, seek or change volume**. It connects to Music Assistant's
WebSocket API with a long-lived token, reads one player's active queue, and renders synchronized
lyrics and current artwork. There is no local music library, online music account, audio decoder,
audio output or local web server in the application.

## What is included

- Nineteen lyric styles. The original nine are `classic` (流光), `partita` (云阶), `still` (静止),
  `tilt` (倾诉), `claddagh` (回环), `cadenza` (心象), `nebbia` (雾笺), `lumiere` (绘光), and
  `monet` (莫奈). The additional ten are `tune` (调谐), `sonnet` (商籁), `tempera` (凝彩),
  `hanabi` (花火), `machi` (町景), `metaphor` (隐喻), `fume` (浮名), `pendolo` (时计),
  `cappella` (群唱), and `diorama` (镜台).
- Synchronized lyrics supplied by Music Assistant, preferring its `lrc_lyrics` metadata.
  Ordinary LRC gives line-level timing; ma-folia-lyrics estimates word progress within a line for its
  animation. Enhanced LRC word timestamps are respected when present.
- Plain lyrics as a stationary, clearly labelled text view. Missing/unsynchronized lyrics never
  advance on a guessed clock, and ma-folia-lyrics does not fetch lyrics from other services.
- A small configuration file, artwork from Music Assistant, Midnight, Daylight or Transparent
  theme, a configurable render-quality/frame cap, and one lyric timing offset.

The renderer receives no audio stream. Audio-reactive spectrum, beat/stem analysis and optional
backgrounds/cinema/wall modes have been removed. Settings that depend on those inputs have no
effect. The remaining styles animate from media time, lyric text and optional artwork. The
Pi does not need a speaker, sound card or codec installed.

`tune` is a source-level native port of the upstream Tune runtime: its 30 fps ASCII scene grid and
noise/terrain algorithms, 48 × 48 character sheets and eight personas, mood and pet state machines,
little doings, keyword matching, pixel-font lyric wrapping, lane planner and animation
timings all follow the original source. Its pixel-font asset and OFL notices are in `assets/tune`.
`cappella` is a source-level native port of upstream Cappella: deterministic chat message
sequencing, intensity profiles, per-character reveal timing, bubble text metrics, avatar/emoji
assets, colors, shadows, row spring/tween animations and viewport row selection follow the
original source. Its built-in avatar and emoji images and notices are in `assets/cappella`.
`fume` is a source-level native port of upstream Fume: the whole lyric is laid out as an article
(column count and density search for the target page height, body/hero block selection, hero
spanning, deterministic shuffled placement), a spring-driven camera follows the printed glyph
with retarget, overview shot and flight bridge, the idle float runs on the wall clock, the
geometric paper-halo/spark background parallaxes behind it, and blocks print glyph by glyph with
print stamps, colour trails and passed-text fade. Text is shaped through the iced font system so
measurement and drawing agree; canvas text shadows are approximated by a ring of low-alpha copies
and the original's raster snapshot caches are drawn live. With no audio input the spark shapes
receive the silent frame's zero levels; the shared bottom subtitle overlay is outside this app.
`metaphor` is a source-level native port of upstream Metaphor: the cue/shot list compiled from
word onsets, the em-unit compositions, the shot camera with delayed word tracking and reveal/melt
timing, flood transitions, palette/inversion rules, and the deterministic planning of blobs,
collisions, orbiting drops, halftone backdrops, the nineteen line-art figures and marginal notes
follow the original source. Its rendering follows the original two-pass pipeline: glyph cells
(72 px EM, tight/wide blurred channels, dense-glyph weight rule, italic serif notes) and analytic
shape fields are accumulated into an additive ink/tone/accent field and tint buffer, then run
through the develop shader (noisy threshold, halftone dot grid, flow-field warping, paper/ink/
accent/tone mixing, invert/flood, corner marks and grain/specks). Glyph cells use the shared iced
font system with bilinear per-cell sampling; browser Canvas2D rasterisation and GPU derivatives are
matched with native equivalents. With no audio input the audio swell is zero and smart-beat
collisions remain inactive; the shared subtitle overlay is outside this app.
The other six additional styles are still native Rust canvas re-creations of their original
visual identity and lyric timing and are being reworked style by style. Effects that need the
original's audio analysis, interactive camera controls, settings windows, user image/emoji packs,
mods or per-song theme data are intentionally absent. In those styles, `auto` scene/time/weather
choices resolve from the song seed rather than the wall clock, so pausing and seeking always
reproduce the same picture.

Per-style redo marks, tuning tables and every tuning option are listed in
[`STYLE_TUNING.md`](STYLE_TUNING.md).

## Requirements

- Music Assistant **2.10.16 or newer** at a reachable `ws://host:8095/ws` (or a TLS reverse proxy
  with `wss://`). Prefer a current release for the upstream security fixes.
- A long-lived Music Assistant access token, with access to the chosen player and permission to
  read its queue and track metadata. A restricted read-only account is preferable if your Music
  Assistant version supports one.
- ma-folia-lyrics only uses Music Assistant's ordinary WebSocket and authenticated image HTTP endpoints.
  It does not support Home Assistant Ingress or Music Assistant remote-access WebRTC.

Music Assistant normally fills synchronized lyrics from embedded tags, a matching `.lrc` file,
the source provider, LRCLIB, or optionally Genius (plain only). Its first background lookup for
a new track may finish after playback begins; opening the track or refreshing its metadata can
make lyrics available. ma-folia-lyrics picks up later `media_item_updated` metadata without restarting.
See [Music Assistant's lyrics documentation](https://www.music-assistant.io/metadata/lyrics/).

## Configure

Start from [config/folia.example.toml](config/folia.example.toml). Put the real file at
`~/.config/folia/config.toml` (or pass `--config PATH`).

The main settings are `server_url`, `player_id`, `style`, `theme`, and `lyrics_offset_ms`.
Positive offsets delay lyrics, which is useful when speakers are ahead of the HDMI display.
`max_fps` defaults to a conservative 30; try 60 only after checking thermals and frame pacing on
the Pi. `render_scale = 1.0` and `antialias = "auto"` are the normal starting point.

`theme` accepts:

- `midnight`: near-black background with near-white ink, for ordinary dark displays.
- `daylight`: warm off-white background with dark ink and an orange accent, for light displays.
- `transparent`: pure black (`#000000`) with pure-white primary and accent ink, for transparent
  or emissive panels where black areas should be optically clear.

### Transparent displays

Selecting `theme = "transparent"` paints the background pure black instead of the near-black
Midnight shade. On a transparent LCD, black pixels let the background show through while bright
glyphs and effects light up; HDMI carries no alpha channel, so this is the correct way to make
clear regions. The application window itself stays opaque and fullscreen. Do not put a desktop
wallpaper behind a see-through compositor window on the display device, or that wallpaper will
also be visible through the panel.

The sparse styles preserve the most transparency: `classic`, `still`, `tilt`, `partita` and
`cadenza`. `claddagh` adds a ring around the words, and `lumiere` uses light-shaft effects.
`monet` deliberately puts an opaque artwork tile on screen; `nebbia` fills much of the panel
with fog and scenery. Idle and connection messages remain visible as lit text on the panel.

Style tuning can be supplied under `[tuning.<style>_tuning]`, using the same stored tuning keys
as before: every style id in the list above followed by `_tuning` (for example
`classic_tuning`, `monet_tuning`, `hanabi_tuning`, `machi_tuning`). Missing values use
the style defaults. There is no style editor in the display application. Audio-dependent tuning
values do not produce audio-reactive effects. Nested settings, uploaded-image pools and interactive
camera views from the original app are read as defaults or ignored; the flat, in-scope keys are
accepted under the upstream names.

### Token

Keep the token out of `config.toml`. Either set `FOLIA_MA_TOKEN` in the environment or write the
token to the file named by `token_file` (a relative name is resolved beside the configuration).
On Linux a token file readable by group or others is rejected; use `chmod 600`. ma-folia-lyrics does not
write the token anywhere and does not log authentication payloads.

Create the token in Music Assistant under profile/account settings, then find the player ID:

```bash
printf '%s\n' 'replace-with-long-lived-token' > ~/.config/folia/ma-token
chmod 600 ~/.config/folia/ma-token
folia --config ~/.config/folia/config.toml --list-players
```

The listing needs valid `server_url` and token settings but may have an empty `player_id`.
After choosing an ID, set it in the configuration and validate:

```bash
folia --config ~/.config/folia/config.toml --check-config
```

## Raspberry Pi 4 setup

Use 64-bit Raspberry Pi OS with a desktop session and autologin. The current desktop's Wayland
or X11 compositor presents ma-folia-lyrics fullscreen; it does not take over DRM/KMS directly. A Pi 4
with the standard Mesa V3DV Vulkan driver is the intended GPU path. The app also builds on a
desktop OS for setup/testing, but the Pi is the target appliance.

1. Install build tools and graphics/development packages. On Raspberry Pi OS (64-bit):

   ```bash
   sudo apt update
   sudo apt install -y build-essential pkg-config cmake libwayland-dev libxkbcommon-dev \
     libfontconfig1-dev libudev-dev libvulkan1 mesa-vulkan-drivers
   ```

   Install Rust using <https://rustup.rs>; the repository's `rust-toolchain.toml` selects
   Rust 1.99.1 with rustfmt and Clippy. Native compilation on the Pi is slow but needs no
   cross-compilation sysroot. Cross-compilation from another machine requires its own
   `aarch64-unknown-linux-gnu` linker and target sysroot.

2. Build and install into a per-user directory beside its assets:

   ```bash
   cargo build --release -p folia-app
   mkdir -p ~/.local/share/folia/assets/nebbia ~/.config/folia
   install -m 755 target/release/folia ~/.local/share/folia/folia
   cp -r assets/. ~/.local/share/folia/assets/
   install -m 644 config/folia.example.toml ~/.config/folia/config.toml
   install -m 600 /dev/null ~/.config/folia/ma-token
   ```

   Edit `~/.config/folia/config.toml`, write the token into `~/.config/folia/ma-token`, and set
   `token_file = "ma-token"` or leave it omitted when using `FOLIA_MA_TOKEN`. The Nebbia stroke
   data and drop texture in `assets/nebbia/` are required; the other bundled assets are icons.

3. Register automatic desktop-login startup with the supplied scripts. From an extracted release
   bundle (this also installs the executable, launcher, config and assets under
   `~/.local/share/folia`). The Tune style's pixel font and its OFL notices live in
   `assets/tune/`; without them Tune falls back to drawing its lyrics with the system font.

   ```bash
   cd ~/ma-folia-lyrics-linux-arm64
   chmod +x folia packaging/install-autostart.sh packaging/start-folia.sh
   ./packaging/install-autostart.sh
   ```

   For a native source build, first install the executable and assets under
   `~/.local/share/folia` as in step 2, then run the same installer from the repository checkout.
   The installer never overwrites an existing `config.toml` or token. If no config exists it copies
   the example and exits once so you can edit it and save the token, then you run it again.

   The installer creates `~/.config/autostart/ma-folia-lyrics.desktop`. The launcher in
   `~/.local/share/folia/start-folia.sh` finds the graphical display, prevents duplicate starts,
   disables X11 blanking/DPMS and reasserts it while the display runs, then launches the app.
   Start it immediately with `~/.local/share/folia/start-folia.sh`; it logs to
   `~/.local/state/folia/autostart.log`. On a Wayland desktop, `xset` cannot control blanking, so
   disable idle blanking in the desktop settings instead.

   For desktop environments that provide an active `graphical-session.target`, the optional
   [packaging/folia-lyrics.service](packaging/folia-lyrics.service) user service is an alternative:

   ```bash
   mkdir -p ~/.config/systemd/user
   install -m 644 packaging/folia-lyrics.service ~/.config/systemd/user/folia-lyrics.service
   systemctl --user daemon-reload
   systemctl --user enable --now folia-lyrics.service
   journalctl --user -u folia-lyrics.service -f
   ```

4. In Raspberry Pi Configuration/desktop settings, disable screen blanking and automatic screen
   lock, and make sure the desktop session stays logged in. Those are compositor power settings;
   an application cannot reliably override them. Set the transparent display's native HDMI mode
   as the default desktop mode. ma-folia-lyrics requests fullscreen on the session's display and
   lays out for its actual resolution; no resolution is hard-coded. Do not connect the Pi to
   audio equipment.

For a manual run, invoke `~/.local/share/folia/folia --config ...` from the graphical session so
it inherits `WAYLAND_DISPLAY`/`DISPLAY` and the user runtime directory. `--help` lists options.

## Screen states and troubleshooting

Normal playback shows only lyric animation. A transient message appears while connecting,
waiting for the configured player, reconnecting, or after an authorization/configuration error.
The last known animation freezes while disconnected rather than continuing to drift.

- **Waiting for the selected player**: the player ID is wrong, disabled/unavailable, or that
  player is not using its Music Assistant queue. Playing from a phone's native Spotify app, for
  example, is not the Music Assistant queue and cannot supply synchronized lyrics here.
- **No timed lyrics yet / no timed lyrics available**: the track is playing but its metadata has
  no usable `lrc_lyrics`. Plain `lyrics` are shown without invented timing. Fix the lookup
  sources in Music Assistant, then refresh the item or replay it.
- **Access denied**: check token expiry, the account's access to this player, and its queue /
  track-metadata read permissions. ma-folia-lyrics stops retrying a denied token instead of locking out
  the account. Restart the service after fixing the token file.
- **Disconnected**: check the Pi's network/DNS, Music Assistant status, URL, and TLS certificate
  when using `wss://`. ma-folia-lyrics retries with bounded backoff and resynchronizes from a fresh queue
  snapshot. Clocks on both machines should be NTP-synchronized.
- **Out of sync with the room**: first let playback settle; smooth corrections absorb normal
  polling jitter. Then adjust `lyrics_offset_ms`. The display can only follow Music Assistant's
  reported position; a speaker's own DSP/buffering latency is unknowable from the Pi.
- **Performance**: lower `max_fps` to 24 or 30, use `render_scale = 1.0`, and keep
  `antialias = "auto"`. Nebbia, Lumiere, Monet, Hanabi, Sonnet, Tempera, Metaphor, Machi, and
  Diorama do more drawing work than Classic/Still; Tune renders on a small pixel grid.
  Frame drops lose smoothness but frame scheduling is deadline-based, so they do not change the
  media clock. Paused/idle/static states do not schedule a continuous redraw loop.

## How it works

The network worker in `folia-ma` runs on its own thread. It sends only authentication and
read-only commands: the selected player's active queue, on-demand full track metadata, and
authenticated artwork GETs. Music Assistant pushes queue, time and metadata events after login.
An event is accepted only for the active queue/item; lagging network tasks are discarded by the
renderer's queue-item key. Artwork is thumbnailed off the UI thread and kept in a small bounded
cache.

`folia-app` converts Music Assistant's LRC/plain metadata and keeps a monotonic playback clock.
Playing reports are extended from a local monotonic anchor, never by counting frames. A fresh
report with a small residual is slewed; a confirmed seek, track change or restart snaps. Pausing
or uncertainty freezes it. The cloneable snapshots and pure clock are tested without a GPU.

The remaining renderer crates are `folia-visualizer` (the nineteen lyric styles and their shaders),
`folia-render` (the wgpu/iced glyph, blur and capture support those styles use), `folia-lyrics`
(LRC parsing and grapheme/sentence/layout timing helpers), and `folia-core` (shared plain data).
The patched `cryoglyph` text renderer is unchanged. Retired player, library, provider, account,
AI, audio-analysis, settings UI, backgrounds and cinema code has been removed.

## Development checks

```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo build -p folia-app
```

The `test-ma` suite starts a local mock WebSocket peer and drives the real worker through
authentication, queue polling, on-demand lyrics fetch, pushed metadata and invalid-token
handling. It requires no Music Assistant instance or display server.

**Still requires target hardware:** a real Music Assistant server and a Pi 4 driving the target
display over HDMI for frame-pacing/thermal measurements, long-run stability, actual Vulkan
presentation and audible sync calibration. Those cannot be certified by desktop unit tests.

Only `aarch64`/desktop builds of this reduced workspace are intended; the old multi-platform
player and its live-service tests are gone.

## Credits and licensing

**ma-folia-lyrics is a lyric-only derivative, not a replacement credit for the people whose work it
uses.**

- The lyric styles, their animation algorithms, shaders, visual design and tuning values come from
  [Folia](https://github.com/chthollyphile/folia-major) by **chthollyphile** and its contributors.
  Their copyright and AGPL-3.0-only notices remain in the source and are not renamed away by this
  project's name. The ten added styles are native ports of the upstream modes at commit
  `72aba91dc2cb727eead2769a7adc7b8bb4021517`.
- The Rust renderer foundation is adapted from
  [Folia-rust](https://github.com/Techuouo520/Folia-rust) by **Techuouo520** and its contributors.
  This project removes the player and unrelated features and adds the read-only Music Assistant
  lyric-display path.
- `crates/cryoglyph` is the patched [iced-rs cryoglyph](https://github.com/iced-rs/cryoglyph) text
  renderer (MIT OR Apache-2.0 OR Zlib); the change is documented in `crates/cryoglyph/PATCH.md`.
- Nebbia's stroke medians come from **AnimCJK**, under the Arphic Public License. Its raindrop
  texture comes from **SardineFish's raindrop-fx**, under the MIT License. The applicable notices
  remain in `assets/nebbia`.
- Tune's `assets/tune/fusion-pixel-10px.fpx` is a converted subset of **Fusion Pixel Font** release
  2026.11.10 (which merges Ark Pixel, Galmuri and BoutiqueBitmap9x9), distributed under the SIL
  Open Font License 1.1. Its OFL notices remain in `assets/tune/`.
- ma-folia-lyrics also builds on iced, wgpu, cosmic-text, and the other Rust dependencies recorded
  in `Cargo.lock`; their own licenses continue to apply.

The project as a whole is distributed under GNU AGPL-3.0-only; see [LICENSE](LICENSE) and
[CONTRIBUTING.md](CONTRIBUTING.md). The third-party Nebbia assets remain under their stated
licenses rather than AGPL. Redistribute the complete corresponding source along with binaries as
required by the AGPL, and keep the upstream notices intact.
