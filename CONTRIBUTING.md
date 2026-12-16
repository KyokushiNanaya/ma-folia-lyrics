# Contributing

ma-folia-lyrics is a lyric-only display for Music Assistant. Keep changes within that boundary: no audio
playback/output, library, online account/provider, AI, ambient background, wallpaper, cinema or
settings-workbench code should be reintroduced.

## Build and checks

Rust 1.99.1 is pinned in `rust-toolchain.toml`. Run from the repository root:

```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test -p folia-ma --lib
cargo test -p folia-app --bin folia
cargo test --manifest-path test/Cargo.toml -p test-ma
cargo build -p folia-app
```

The separate `test` workspace contains focused integration tests and is intentionally not a
member of the main workspace. Keep fixture responses sanitized; never commit real tokens,
cookies, server IDs or private URLs.

## Boundaries

- `folia-ma`: read-only Music Assistant transport, protocol normalization, reconnect and metadata
  /artwork retrieval. Do not send playback, volume, seek, queue-edit or configuration commands.
- `folia-app`: configuration, lyric adaptation, playback clock, rendering lifecycle and status.
  Network, HTTP and image decoding stay off the UI thread. `PlaybackClock` stays pure and
  deterministic so it can be tested with explicit time.
- `folia-visualizer`: the nine lyric styles and their own drawing layers. Do not add ambient
  wallpapers or audio-reactive dependencies; the display receives no audio.
- `folia-render`, `folia-lyrics`, `folia-core`: shared low-level rendering, LRC/timing helpers,
  and plain data. Keep them free of Music Assistant networking or UI state.

Reports from Music Assistant are approximate media time; do not make frames increment a clock.
Keep the distinction between synchronized and plain lyrics honest, and never invent timing for
unsynchronized text.

## Code rules

- The workspace forbids `unsafe`, `unwrap`, `expect`, `panic`, debug printing and stdout/stderr
  macros in shipped crates. Tests and the accepted upstream text-renderer exception are scoped.
  Do not weaken lint levels to bypass a finding.
- Use `tracing`, not print macros, for diagnostics. Error values may be logged with their source;
  never log a token, raw authentication frame, or private payload.
- Use `thiserror` in library crates and `anyhow` at the application boundary.
- The UI thread and render callbacks do not perform network/disk I/O. Artwork decode runs on the
  worker's blocking pool. Active animation frames must not block on network work.
- No continuous redraw when idle or paused; schedule while playing from monotonic deadlines.
- Preserve retained style drawing constants, easing and shader code unless fixing a measured
  regression. New shaders are WGSL.
- Credentials come from `FOLIA_MA_TOKEN` or a user-only token file; never put a real token in a
  committed config. Do not reintroduce keyring/account storage for this appliance.
- New dependencies belong in the root `[workspace.dependencies]`. Prefer existing dependencies
  and remove anything that only served a deleted feature. Licenses must be AGPL-compatible.
- Formatting is standard `rustfmt`. Keep comments concise, in English, explaining why; public
  items have doc comments. Text files use LF newlines and end with a newline.

## Pull requests

Keep each change focused. Include the user-visible effect, failure modes considered and checks
run. For timing or protocol changes include fixture/table tests; for style changes note whether a
Pi 4 was actually tested at the target resolution. Hardware claims require measurements from
real hardware.

## License and attribution

The project is AGPL-3.0-only. By contributing you agree your changes are provided under that
license. Keep upstream notices for copied/ported style code, AnimCJK data, the raindrop texture
and the patched `cryoglyph` renderer, including attribution to the original Folia project.
Do not remove attribution while trimming features.
