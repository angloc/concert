# Agent rules

Read POLICY.md.

## Project
Concert renders scores and lyrics with modelled voices and instruments. The Danny Boy page combines the mix and a hand-drawn film for offline playback. Bundled productions include Danny Boy, Wild Rover, Row Home and The Leaving of Liverpool.

## Mandates
- **Deterministic builds.** Seed every random choice. The same source and `VERSION_TAG` must build a byte-identical page. Rationale: [architecture](docs/knowledge/architecture.md).
- **General model corrections.** A correction to the voice model's physics or timing applies to every song and every voice. Never add a per-song or per-singer exception to the model. Rationale: [model corrections](docs/knowledge/performance/model-corrections.md).
- **Song data in song folders.** Put song-specific data (words, tune, interpretation, personas) only in `songs/<name>/`. Keep the engine, voice, band and mix song-neutral. Rationale: [decision 0007](docs/decisions/0007-songs-and-singers-in-folders.md).

## Exceptions
- [Decision 0033](docs/decisions/0033-verify-with-short-productions.md) selects short test media in CI and tests full artefacts on tags.
- [Decision 0032](docs/decisions/0032-verify-each-ci-tree-once.md): CI can omit full verification for an unchanged or previously verified tree.
- [Decision 0012](docs/decisions/0012-film-exception.md): `film/` is outside the JavaScript profile.
- [Decision 0022](docs/decisions/0022-baseline-exceptions.md): four features beyond Baseline 2025 stay in the page.

## Commands
- `make audio` renders a fresh native take in `build/take` or `TAKE`. `make native-cli` builds the binary for `uv run concert`. Use `render --build DIR --film` for film timing and `concert-flac` for tagging and size control. Replay [preserved parity fixtures](tests/fixtures/parity/README.md) in verification.
- Native voices use the calibrated `compiled.voice` beside each profile. `make verify-singers` compares these with fresh fits.
- Capture stills: `uv run concert-shot --at 10,40 --out build/x.jpg`. Draw a test sheet: `--fn worldSheet --k 5`.
- Export a video excerpt: `uv run concert-record build/x.mp4 build/song.flac --from 10 --to 20`. `make export` exports the whole film.
- Transpose for a test render: set `transpose_semitones` in the production descriptor.
