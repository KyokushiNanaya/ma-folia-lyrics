# Development

This document describes how ma-folia-lyrics is put together and the checks used while developing
it. Contribution rules and pull-request expectations are in [`CONTRIBUTING.md`](CONTRIBUTING.md).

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

The remaining renderer crates are:

- `folia-visualizer` — the nineteen lyric styles and their shaders.
- `folia-render` — the wgpu/iced glyph, blur and capture support those styles use.
- `folia-lyrics` — LRC parsing and grapheme/sentence/layout timing helpers.
- `folia-core` — shared plain data.

The patched `cryoglyph` text renderer is unchanged. Retired player, library, provider, account,
AI, audio-analysis, settings UI, backgrounds and cinema code has been removed.

## Development checks

Rust 1.99.1 is pinned in `rust-toolchain.toml`. Run from the repository root:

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

## Style fidelity

The original nine styles are baseline native implementations. The ten added styles are being
reworked as source-faithful native ports; the current per-style status and tuning options are
tracked in [`STYLE_TUNING.md`](STYLE_TUNING.md).
