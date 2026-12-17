# Style tuning status

Tracking ledger for the source-fidelity rework of the lyric styles (layout, font size,
colors, animation duration and easing).

Upstream reference: `chthollyphile/folia-major` at
`72aba91dc2cb727eead2769a7adc7b8bb4021517`.

## Status meanings

- **Faithful** — source-level native Rust port matching the upstream implementation.
- **Pending** — native canvas approximation; the source-faithful redo has not been done.
- **Baseline** — existing native implementation that predates the ten-style backfill
  (not part of that redo list).

Configure any style's options under `[tuning.<table>]` in the config file.

## Redo marks

The ten styles added in the backfill:

- [x] `tune` — faithful source port complete
- [x] `cappella` — faithful source port complete
- [x] `fume` — faithful source port complete
- [ ] `pendolo` — approximation, faithful redo pending
- [ ] `hanabi` — approximation, faithful redo pending
- [ ] `diorama` — approximation, faithful redo pending
- [x] `metaphor` — faithful source port complete
- [ ] `sonnet` — approximation, faithful redo pending
- [ ] `tempera` — approximation, faithful redo pending
- [ ] `machi` — approximation, faithful redo pending

## All styles

| Style | ID | Tuning table | Mark |
| --- | --- | --- | --- |
| Classic | `classic` | `classic_tuning` | Baseline |
| Partita | `partita` | `partita_tuning` | Baseline |
| Still | `still` | `still_tuning` | Baseline |
| Tilt | `tilt` | `tilt_tuning` | Baseline |
| Claddagh | `claddagh` | `claddagh_tuning` | Baseline |
| Cadenza | `cadenza` | `cadenza_tuning` (alias `cadenze_tuning`) | Baseline |
| Nebbia | `nebbia` | `nebbia_tuning` | Baseline |
| Lumiere | `lumiere` | `lumiere_tuning` | Baseline |
| Monet | `monet` | `monet_tuning` | Baseline |
| Cappella | `cappella` | `cappella_tuning` | **Faithful** |
| Fume | `fume` | `fume_tuning` | **Faithful** |
| Pendolo | `pendolo` | `pendolo_tuning` | Pending |
| Tune | `tune` | `tune_tuning` | **Faithful** |
| Diorama | `diorama` | `diorama_tuning` | Pending |
| Hanabi | `hanabi` | `hanabi_tuning` | Pending |
| Machi | `machi` | `machi_tuning` | Pending |
| Metaphor | `metaphor` | `metaphor_tuning` | **Faithful** |
| Sonnet | `sonnet` | `sonnet_tuning` | Pending |
| Tempera | `tempera` | `tempera_tuning` | Pending |

## Config syntax

Put each style's options in its own table under the top-level `[tuning]` section of
`config.toml`:

```toml
[tuning.tune_tuning]
scene = "hills"

[tuning.lumiere_tuning]
renderQuality = "balanced"
```

- **switch** — TOML boolean: `mirrorLayout = true`.
- **select** / **picture select** — a quoted string from the allowed list. A select whose
  allowed values include `true` and `false` also accepts a TOML boolean.
- **slider** — a TOML number. Values outside the range are clamped to it.
- **member** — a TOML array of quoted option names, e.g. `layouts = ["ribbon", "columns"]`.
  Omitted options are off. If a list does not allow an empty array, omitting all options
  (or giving none that are valid) leaves the defaults in place.
- **text** — a TOML string.
- Missing keys use the default shown. Choices outside the allowed list are ignored and the
  default remains.

## Tuning options

Every style's stored table is `[tuning.<table>]` in `config.toml`. Keys, allowed values/ranges and defaults are listed below; see the config syntax notes above.

### Classic — `[tuning.classic_tuning]`

| Option | Type | Allowed values / range | Default |
| --- | --- | --- | --- |
| `enableWordRotation` | switch | `true`, `false` | `true` |
| `useLegacyLayout` | select | `false`, `true` | `false` |
| `breathingFloatMultiplier` | slider | 0–2 (step 0.05) | `1` |
| `wordSpacing` | slider | 0–2 (step 0.05) | `0.7` |
| `avoidOverlap` | switch | `true`, `false` | `false` |

### Partita — `[tuning.partita_tuning]`

| Option | Type | Allowed values / range | Default |
| --- | --- | --- | --- |
| `showGuideLines` | switch | `true`, `false` | `true` |
| `useSemanticLayout` | switch | `true`, `false` | `true` |
| `staggerMin` | slider | 0–180 (step 5) | `20` |
| `staggerMax` | slider | 0–180 (step 5) | `100` |
| `avoidOverlap` | switch | `true`, `false` | `false` |

### Still — `[tuning.still_tuning]`

No configurable options are declared.

### Tilt — `[tuning.tilt_tuning]`

| Option | Type | Allowed values / range | Default |
| --- | --- | --- | --- |
| `colorScheme` | picture select | `default`, `swap`, `accentAll`, `primaryAll` | `default` |
| `splitProbability` | slider | 0–1 (step 0.05) | `0.75` |
| `tiltStyleProbability` | slider | 0–1 (step 0.05) | `0.35` |

### Claddagh — `[tuning.claddagh_tuning]`

| Option | Type | Allowed values / range | Default |
| --- | --- | --- | --- |
| `focusScaleRatio` | slider | 0–1.5 (step 0.05) | `0.65` |
| `radiusScale` | slider | 0.5–1.5 (step 0.05) | `1` |
| `positionX` | slider | -40–40 (step 1) | `0` |
| `positionY` | slider | -40–40 (step 1) | `0` |
| `ellipseTiltDeg` | slider | 0–60 (step 1) | `45` |
| `showAxisLine` | switch | `true`, `false` | `true` |
| `letterSpacingOffset` | slider | -5–20 (step 0.5) | `0` |
| `showTranslation` | switch | `true`, `false` | `false` |
| `translationScale` | slider | 0.5–2 (step 0.05) | `1` |
| `translationLetterSpacingOffset` | slider | -5–20 (step 0.5) | `0` |

### Cadenza — `[tuning.cadenza_tuning]`

Alias accepted: `[tuning.cadenze_tuning]`.

No configurable options are declared.

### Nebbia — `[tuning.nebbia_tuning]`

| Option | Type | Allowed values / range | Default |
| --- | --- | --- | --- |
| `behind` | select | `night`, `aquarium`, `backdrop` | `night` |
| `jellies` | slider | 0–24 (step 1) | `16` |
| `jellySize` | slider | 0.5–1.8 (step 0.05) | `1` |
| `bubbles` | slider | 0–1 (step 0.05) | `0.6` |
| `scenery` | member | `spot`, `buildings`, `lights`, `cars`, `road` | `spot`, `buildings`, `lights`, `cars`, `road` |
| `rain` | select | `slant`, `straight`, `off` | `slant` |
| `strokeWidth` | slider | 0.04–0.16 (step 0.005) | `0.09` |
| `writeSpeed` | slider | 0.4–2.5 (step 0.05) | `1` |
| `jitter` | slider | 0–1.5 (step 0.05) | `0.6` |
| `warp` | slider | 0–1.5 (step 0.05) | `0.6` |
| `doodle` | slider | 0–1 (step 0.05) | `0.3` |
| `mist` | slider | 0.2–1 (step 0.01) | `0.75` |
| `hold` | slider | 0–6 (step 0.1) | `1.2` |
| `refog` | slider | 0.5–12 (step 0.5) | `4` |
| `credits` | switch | `true`, `false` | `true` |
| `appear` | member | `write`, `fade`, `breath` | `write`, `fade` |
| `fade` | member | `fog`, `fingers` | `fog` |
| `layouts` | member | `ribbon`, `lines2`, `lines3`, `cross`, `pillar`, `header`, `badge`, `columns`, `orbit` | `ribbon`, `lines2`, `lines3`, `cross`, `pillar`, `header`, `badge`, `columns`, `orbit` |
| `busSpeed` | slider | 0–3 (step 0.05) | `1` |
| `neon` | slider | 0–2 (step 0.05) | `1` |
| `bump` | slider | 0–2.5 (step 0.05) | `1` |
| `spot` | slider | 0–2 (step 0.05) | `0.5` |
| `spotX` | slider | 0–1 (step 0.01) | `0.8` |
| `glass` | select | `rain`, `dew`, `snow` | `rain` |
| `rainHit` | slider | 0–3 (step 0.05) | `1` |
| `rainBig` | slider | 0–2 (step 0.05) | `1` |
| `dew` | slider | 0–1.5 (step 0.05) | `1` |
| `dewSize` | slider | 0.5–2 (step 0.05) | `1` |
| `dewGlint` | slider | 0–2 (step 0.05) | `1` |
| `snow` | slider | 0–3 (step 0.05) | `1` |
| `snowSize` | slider | 0.5–2 (step 0.05) | `1` |
| `snowMelt` | slider | 0.25–3 (step 0.05) | `1` |

### Lumiere — `[tuning.lumiere_tuning]`

| Option | Type | Allowed values / range | Default |
| --- | --- | --- | --- |
| `lightIntensity` | slider | 0.3–2 (step 0.05) | `1` |
| `audioResponse` | slider | 0–2 (step 0.05) | `1` |
| `bloom` | slider | 0–2 (step 0.05) | `1` |
| `textBloom` | slider | 0–2 (step 0.05) | `1` |
| `darkField` | slider | 0–1 (step 0.01) | `0.75` |
| `fogDensity` | slider | 0–2 (step 0.05) | `1` |
| `fogOctaves` | slider | 2–6 (step 1) | `5` |
| `moteAmount` | slider | 0–2 (step 0.05) | `1` |
| `frontBokeh` | switch | `true`, `false` | `true` |
| `lineArt` | switch | `true`, `false` | `true` |
| `overlayFrame` | switch | `true`, `false` | `true` |
| `textOnly` | switch | `true`, `false` | `false` |
| `unlitOpacity` | slider | 0.05–0.6 (step 0.01) | `0.22` |
| `windowNeighbors` | select | `1`, `2` | `2` |
| `decay` | slider | 0–2 (step 0.05) | `1` |
| `echo` | slider | 0–2 (step 0.05) | `1` |
| `trails` | switch | `true`, `false` | `true` |
| `hideTrails` | switch | `true`, `false` | `false` |
| `seamlessTransitions` | switch | `true`, `false` | `true` |
| `themeColorMix` | slider | 0–1 (step 0.01) | `0.3` |
| `keywordColors` | switch | `true`, `false` | `true` |
| `themeIcons` | switch | `true`, `false` | `true` |
| `renderQuality` | select | `full`, `balanced`, `low` | `full` |

### Monet — `[tuning.monet_tuning]`

Editor-only action buttons (not config values): `uploadPortrait`, `clearPortrait`.

| Option | Type | Allowed values / range | Default |
| --- | --- | --- | --- |
| `fontScale` | slider | 0.7–1.5 (step 0.05) | `1.2` |
| `mirrorLayout` | switch | `true`, `false` | `false` |
| `keywordColoringEnabled` | switch | `true`, `false` | `true` |
| `showDescription` | switch | `true`, `false` | `true` |
| `descriptionVisibility` | select | `auto`, `always`, `hidden` | `auto` |
| `customDescription` | text | string, max 120 characters | (empty) |
| `portraitSource` | select | `cover`, `custom (requires portraitPath)`, `none` | `cover` |
| `portraitStyle` | picture select | `rectangular`, `square` | `square` |
| `showPortraitDragHanger` | switch | `true`, `false` | `true` |
| `portraitHangerVisibility` | select | `auto`, `always`, `hidden` | `auto` |
| `portraitOffsetX` | slider | -150–0 (step 1) | `0` |
| `showAudioVisualization` | switch | `true`, `false` | `true` |
| `audioStyle` | picture select | `bar`, `line` | `bar` |

### Cappella — `[tuning.cappella_tuning]`

| Option | Type | Allowed values / range | Default |
| --- | --- | --- | --- |
| `showEmoMessages` | switch | `true`, `false` | `true` |
| `avatarSource` | select | `cover`, `builtin`, `color`, `custom` | `cover` |
| `emojiPackSource` | select | `builtin`, `custom` | `builtin` |

### Fume — `[tuning.fume_tuning]`

| Option | Type | Allowed values / range | Default |
| --- | --- | --- | --- |
| `hidePrintSymbols` | switch | `true`, `false` | `false` |
| `disableGeometricBackground` | switch | `true`, `false` | `true` |
| `backgroundObjectOpacity` | slider | 0–1 (step 0.05) | `0.5` |
| `textHoldRatio` | slider | 0–1 (step 0.05) | `1` |
| `cameraTrackingMode` | select | `smooth`, `stepped` | `smooth` |
| `cameraSpeed` | slider | 0.55–1.85 (step 0.05) | `1` |
| `glowIntensity` | slider | 0–1.8 (step 0.05) | `1` |
| `heroScale` | slider | 0.82–1.32 (step 0.02) | `1` |

Legacy `textHoldStyle = "dimmed"` (with no `textHoldRatio`) is read as `textHoldRatio = 0.5`;
an explicit `textHoldRatio` wins. `disableGeometricBackground` gates the original app's shared
geometric background layer, which this application does not draw; Fume's own rings, crosses and
sparks follow `backgroundObjectOpacity`.

### Pendolo — `[tuning.pendolo_tuning]`

| Option | Type | Allowed values / range | Default |
| --- | --- | --- | --- |
| `arcRadius` | slider | 0.25–0.8 (step 0.01) | `0.42` |
| `arcAngleDeg` | slider | 40–160 (step 1) | `100` |
| `wheelCenterX` | slider | -0.3–0.5 (step 0.01) | `0` |
| `wheelCenterY` | slider | 0.2–0.8 (step 0.01) | `0.5` |
| `tickSnappiness` | slider | 0.5–2 (step 0.05) | `2` |
| `activeScale` | slider | 1–1.6 (step 0.01) | `1.25` |
| `showGearDecor` | select | `none`, `subtle`, `full` | `subtle` |
| `showCenterGradient` | switch | `true`, `false` | `true` |
| `showCoverOnWatchFace` | switch | `true`, `false` | `false` |
| `enableLineGlow` | switch | `true`, `false` | `false` |
| `mirrorLayout` | switch | `true`, `false` | `false` |

### Tune — `[tuning.tune_tuning]`

| Option | Type | Allowed values / range | Default |
| --- | --- | --- | --- |
| `character` | select | `original`, `chatgpt`, `claude`, `deepseek`, `gemini`, `folia`, `kimi`, `glm` | `original` |
| `scene` | select | `auto`, `flight`, `hills`, `room`, `snow` | `auto` |
| `keywordColors` | switch | `true`, `false` | `true` |

### Diorama — `[tuning.diorama_tuning]`

| Option | Type | Allowed values / range | Default |
| --- | --- | --- | --- |
| `cameraSpeed` | slider | 0.1–3 (step 0.05) | `1` |
| `motionAmount` | slider | 0–2 (step 0.05) | `1` |
| `geometryMode` | select | `all`, `clouds`, `strands`, `blobs`, `ribbons`, `rings` | `all` |
| `particleDensity` | slider | 96–1536 (step 24) | `576` |
| `particleScale` | slider | 0.65–1.6 (step 0.05) | `1` |
| `showParticles` | switch | `true`, `false` | `true` |
| `particleGlowEnabled` | switch | `true`, `false` | `true` |
| `particleGlowIntensity` | slider | 0.1–1.5 (step 0.05) | `0.65` |
| `backgroundParticleCircumference` | slider | 4–48 (step 2) | `28` |
| `backgroundParticleRadial` | slider | 1–4 (step 1) | `2` |
| `glowEnabled` | switch | `true`, `false` | `true` |
| `glowIntensity` | slider | 0–2 (step 0.05) | `1` |
| `soulEnabled` | switch | `true`, `false` | `true` |
| `soulIntensity` | slider | 0–2 (step 0.05) | `1` |
| `soulActiveEnabled` | switch | `true`, `false` | `false` |
| `gradientEnabled` | switch | `true`, `false` | `false` |
| `gradientIntensity` | slider | 0–2 (step 0.05) | `1` |
| `keywordColoringEnabled` | switch | `true`, `false` | `true` |
| `particleGlowStrength` | slider | 0–2 (step 0.05) | `1` |

### Hanabi — `[tuning.hanabi_tuning]`

| Option | Type | Allowed values / range | Default |
| --- | --- | --- | --- |
| `colorMode` | select | `theme`, `vivid`, `mixed` | `mixed` |
| `sparkAmount` | slider | 0–2 (step 0.05) | `1` |
| `ornamentAmount` | slider | 0–2 (step 0.05) | `1` |
| `textMotion` | slider | 0–2 (step 0.05) | `1` |
| `blockOpacity` | slider | 0–1 (step 0.01) | `1` |
| `riseSpeed` | slider | 0–2 (step 0.05) | `1` |
| `spin` | slider | 0–2 (step 0.05) | `1` |
| `ambient` | slider | 0–2 (step 0.05) | `1` |
| `glow` | slider | 0–2 (step 0.05) | `1` |
| `sky` | slider | 0–1 (step 0.01) | `0.85` |
| `collage` | slider | 0–2 (step 0.05) | `1` |
| `launches` | switch | `true`, `false` | `true` |
| `overlayFrame` | switch | `true`, `false` | `true` |

### Machi — `[tuning.machi_tuning]`

| Option | Type | Allowed values / range | Default |
| --- | --- | --- | --- |
| `scene` | select | `auto`, `konbini`, `station`, `kowloon` | `auto` |
| `timeOfDay` | select | `auto`, `day`, `dusk`, `night` | `auto` |
| `weather` | select | `auto`, `clear`, `rain`, `fog`, `snow` | `auto` |
| `camera` | select | `default`, `custom` | `default` |
| `motion` | switch | `true`, `false` | `true` |
| `motionSpeed` | slider | 0.2–2 (step 0.05) | `1` |
| `aperture` | slider | 1.4–16 (step 0.1) | `8` |
| `dof` | switch | `true`, `false` | `true` |
| `focus` | slider | 0–1 (step 0.01) | `0.5` |
| `tiltShift` | switch | `true`, `false` | `false` |
| `reflections` | switch | `true`, `false` | `true` |
| `shadows` | switch | `true`, `false` | `true` |
| `bloom` | switch | `true`, `false` | `true` |
| `autoQuality` | switch | `true`, `false` | `true` |
| `ambientActors` | switch | `true`, `false` | `true` |
| `ownSky` | switch | `true`, `false` | `true` |

### Metaphor — `[tuning.metaphor_tuning]`

| Option | Type | Allowed values / range | Default |
| --- | --- | --- | --- |
| `cutPace` | slider | 0.4–2 (step 0.05) | `1` |
| `cameraMotion` | slider | 0–2 (step 0.05) | `1` |
| `flow` | slider | 0–2 (step 0.05) | `1` |
| `blobs` | slider | 0–2 (step 0.05) | `1` |
| `halftone` | slider | 0.5–2.5 (step 0.05) | `1` |
| `grain` | slider | 0–2 (step 0.05) | `1` |
| `negative` | switch | `true`, `false` | `true` |
| `flip` | switch | `true`, `false` | `false` |
| `keywordColors` | switch | `true`, `false` | `false` |
| `transitions` | switch | `true`, `false` | `true` |

Metaphor's tuning keys, defaults, ranges and 0.05 slider steps match its original `types.ts` and
settings panel. The original's resolution/antialias override is handled by this application's
shared render-quality setting. The WebGL ink-field threshold, halftone screen, flow-field
deformation and film grain are approximated natively with iced canvas geometry; layout, camera,
timing, palette and deterministically planned shapes/figures follow the original source. The
smart-beat collision effect is inactive without beat data, and the original audio swell is zero
with this application's silent audio frame.

### Sonnet — `[tuning.sonnet_tuning]`

| Option | Type | Allowed values / range | Default |
| --- | --- | --- | --- |
| `outerFrameMode` | select | `none`, `frame`, `full` | `full` |
| `cameraIntensity` | slider | 0–3 (step 0.05) | `1` |
| `typographyMotion` | slider | 0–3 (step 0.05) | `1` |
| `mgDensity` | slider | 0–3 (step 0.05) | `1` |
| `showOnlyText` | switch | `true`, `false` | `false` |
| `showGuide` | switch | `true`, `false` | `true` |
| `showBackgroundMg` | switch | `true`, `false` | `true` |
| `showFixedGeo` | switch | `true`, `false` | `true` |
| `showGiantDecorativeText` | switch | `true`, `false` | `true` |
| `showBackgroundDecor` | switch | `true`, `false` | `true` |
| `enableTransitions` | switch | `true`, `false` | `true` |
| `postProcessEnabled` | switch | `true`, `false` | `false` |
| `postProcessGrain` | slider | 0–1 (step 0.01) | `0.2` |
| `postProcessContrast` | slider | 0–1 (step 0.01) | `0` |
| `postProcessRgbShift` | slider | 0–1 (step 0.01) | `0` |
| `postProcessHalftone` | slider | 0–1 (step 0.01) | `0` |
| `postProcessVignette` | slider | 0–2 (step 0.01) | `0.85` |
| `postProcessLensDistortion` | slider | 0–2 (step 0.01) | `0.3` |
| `postProcessLensDispersion` | slider | 0–1 (step 0.01) | `0.6` |

### Tempera — `[tuning.tempera_tuning]`

| Option | Type | Allowed values / range | Default |
| --- | --- | --- | --- |
| `colorMode` | select | `duo`, `mono`, `gradient` | `duo` |
| `cameraIntensity` | slider | 0–2 (step 0.05) | `1` |
| `glyphMotion` | slider | 0–2 (step 0.05) | `1` |
| `glyphSettleStretch` | slider | 0–1 (step 0.01) | `0.5` |
| `wholeLineLyrics` | switch | `true`, `false` | `false` |
| `depthOfField` | slider | 0–2 (step 0.05) | `1` |
| `depthPan` | slider | 0–2 (step 0.05) | `1` |
| `glyphDepth` | slider | 0–2 (step 0.05) | `1` |
| `textInversion` | switch | `true`, `false` | `true` |
| `showBlocks` | switch | `true`, `false` | `true` |
| `showDecor` | switch | `true`, `false` | `true` |
| `showCornerMarks` | switch | `true`, `false` | `true` |
| `enableTransitions` | switch | `true`, `false` | `true` |
| `postProcessEnabled` | switch | `true`, `false` | `true` |
| `postProcessGrain` | slider | 0–1 (step 0.01) | `0.2` |
| `postProcessVignette` | slider | 0–2 (step 0.01) | `0.7` |

## Updating this file

When a style's redo finishes, check its box above, update its table row to **Faithful**,
and update the status paragraph in `README.md`.
