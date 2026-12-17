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
- [ ] `cappella` — approximation, faithful redo pending
- [ ] `fume` — approximation, faithful redo pending
- [ ] `pendolo` — approximation, faithful redo pending
- [ ] `hanabi` — approximation, faithful redo pending
- [ ] `diorama` — approximation, faithful redo pending
- [ ] `metaphor` — approximation, faithful redo pending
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
| Cappella | `cappella` | `cappella_tuning` | Pending |
| Fume | `fume` | `fume_tuning` | Pending |
| Pendolo | `pendolo` | `pendolo_tuning` | Pending |
| Tune | `tune` | `tune_tuning` | **Faithful** |
| Diorama | `diorama` | `diorama_tuning` | Pending |
| Hanabi | `hanabi` | `hanabi_tuning` | Pending |
| Machi | `machi` | `machi_tuning` | Pending |
| Metaphor | `metaphor` | `metaphor_tuning` | Pending |
| Sonnet | `sonnet` | `sonnet_tuning` | Pending |
| Tempera | `tempera` | `tempera_tuning` | Pending |

When a style's redo finishes, check its box above, update its table row to
**Faithful**, and update the status paragraph in `README.md`.
