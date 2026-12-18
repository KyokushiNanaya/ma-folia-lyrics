# Credits and licensing

**ma-folia-lyrics is a lyric-only derivative, not a replacement credit for the people whose work
it uses.**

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

The project as a whole is distributed under GNU AGPL-3.0-only; see [`LICENSE`](LICENSE) and
[`CONTRIBUTING.md`](CONTRIBUTING.md). The third-party Nebbia assets remain under their stated
licenses rather than AGPL. Redistribute the complete corresponding source along with binaries as
required by the AGPL, and keep the upstream notices intact.
