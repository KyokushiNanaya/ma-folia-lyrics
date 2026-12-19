# Usage and setup

This guide covers configuration, token setup, Raspberry Pi installation and troubleshooting. For a
project overview and a short quick start, see [`README.md`](README.md).

## Configuration

Start from [`config/folia.example.toml`](config/folia.example.toml). Put the real file at
`~/.config/folia/config.toml` (or pass `--config PATH`).

The main settings are `server_url`, `player_id`, `style`, `theme`, and `lyrics_offset_ms`.
Positive offsets delay lyrics, which is useful when speakers are ahead of the HDMI display.
`max_fps` defaults to a conservative 30; try 60 only after checking thermals and frame pacing on
the Pi. `render_scale = 1.0` and `antialias = "auto"` are the normal starting point.

Music Assistant normally fills synchronized lyrics from embedded tags, a matching `.lrc` file, the
source provider, LRCLIB, or optionally Genius (plain only). Its first background lookup for a new
track may finish after playback begins; opening the track or refreshing its metadata can make
lyrics available. ma-folia-lyrics picks up later `media_item_updated` metadata without restarting.
See [Music Assistant's lyrics documentation](https://www.music-assistant.io/metadata/lyrics/).

### Themes

`theme` accepts:

- `midnight`: near-black background with near-white ink, for ordinary dark displays.
- `daylight`: pure-white background with dark ink and an orange accent, for light displays.
- `transparent`: pure black (`#000000`) with pure-white primary and accent ink, for transparent
  or emissive panels where black areas should be optically clear.

#### Transparent displays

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

### Style tuning

Style tuning can be supplied under `[tuning.<style>_tuning]`, using the same stored tuning keys
as before: every style id followed by `_tuning` (for example `classic_tuning`, `monet_tuning`,
`hanabi_tuning`, `machi_tuning`). Missing values use the style defaults. There is no style editor
in the display application. Audio-dependent tuning values do not produce audio-reactive effects.
Nested settings, uploaded-image pools and interactive camera views from the original app are read
as defaults or ignored; the flat, in-scope keys are accepted under the upstream names.

See [`STYLE_TUNING.md`](STYLE_TUNING.md) for the fidelity ledger and the complete tuning table for
each style.

### Token and player ID

Keep the token out of `config.toml`. Either set `FOLIA_MA_TOKEN` in the environment or write the
token to the file named by `token_file` (a relative name is resolved beside the configuration).
On Linux a token file readable by group or others is rejected; use `chmod 600`. ma-folia-lyrics
does not write the token anywhere and does not log authentication payloads.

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
or X11 compositor presents ma-folia-lyrics fullscreen; it does not take over DRM/KMS directly. A
Pi 4 with the standard Mesa V3DV Vulkan driver is the intended GPU path. The app also builds on a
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

   From the extracted release-bundle directory (named
   `folia-lyrics-<version>-linux-arm64` for the workflow build):

   ```bash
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
   [`packaging/folia-lyrics.service`](packaging/folia-lyrics.service) user service is an alternative:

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
  track-metadata read permissions. ma-folia-lyrics stops retrying a denied token instead of
  locking out the account. Restart the service after fixing the token file.
- **Disconnected**: check the Pi's network/DNS, Music Assistant status, URL, and TLS certificate
  when using `wss://`. ma-folia-lyrics retries with bounded backoff and resynchronizes from a
  fresh queue snapshot. Clocks on both machines should be NTP-synchronized.
- **Out of sync with the room**: first let playback settle; smooth corrections absorb normal
  polling jitter. Then adjust `lyrics_offset_ms`. The display can only follow Music Assistant's
  reported position; a speaker's own DSP/buffering latency is unknowable from the Pi.
- **Vertical stripes on a transparent LCD with Daylight**: Daylight uses pure white
  (`#ffffff`), not the original warm off-white (`#f5f5f4`). Transparent LCDs can show their
  column dithering or inversion as faint vertical stripes when a large area is held at a
  near-white intermediate level. Pure white drives every column identically and avoids the
  stripes. A phone camera can still add its own moiré on a bright screen; move the camera
  slightly to distinguish that from stripes visible to the naked eye.
- **Performance**: lower `max_fps` to 24 or 30, use `render_scale = 1.0`, and keep
  `antialias = "auto"`. Nebbia, Lumiere, Monet, Hanabi, Sonnet, Tempera, Metaphor, Machi, and
  Diorama do more drawing work than Classic/Still; Tune renders on a small pixel grid.
  Metaphor's two-pass ink-field/develop renderer currently runs on the CPU and is the heaviest
  style; lower `max_fps` or `render_scale` on slower hardware. Frame drops lose smoothness but
  frame scheduling is deadline-based, so they do not change the media clock. Paused/idle/static
  states do not schedule a continuous redraw loop.
