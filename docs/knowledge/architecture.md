---
type: architecture
title: Architecture
description: The modules of Concert, the design decision each one hides, its interface and code, and how a build flows from score to one HTML page.
---

# Architecture

Concert renders a score with a physical model of a singing voice and modelled instruments. For *Danny Boy*, it combines the mix and a hand-drawn film in one HTML file that plays offline. Every random choice is seeded, so a build is reproducible byte for byte.

The root [Cargo workspace](../../Cargo.toml) contains the [Rust packages](../../crates/). The [singer compiler](../../crates/fit/) calibrates voices and the [production renderer](../../crates/production/) combines prepared parts. The [verification harness](../../benchmarks/rust_verify.py) discovers workspace members and binaries through locked Cargo metadata.

The Python application is one package, `concert`, under `src/concert/`, with one subpackage for each module below. Each command-line stage is a console script (`concert-perform`, `concert-sing` and so on) that calls one `main` function. The data folders (`songs/`, `singers/`, `accents/`), the film (`film/`) and the build directory (`build/`) stay at the repository root, which the package finds as `concert.ROOT`.

The [Rust runtime decision](../decisions/0034-rust-application-runtime.md) assigns musical operations to a shared library. The Python `concert` application still loads complete productions, packages the editor and supplies reference results. The [project plan](../../PROJECT_PLAN.md) tracks the remaining operations.

## Shared application engine

The native application and worker accept authored phrase requests. The separate parity runners also accept prepared packets. The [performance defaults decision](../decisions/0035-performance-defaults.md) defines how the planner resolves a sparse interpretation.

```mermaid
flowchart TD
  CLI[Native command] --> Engine[Concert engine]
  Editor[Browser editor] --> Wasm[Wasm adapter]
  Wasm --> Engine
  Engine --> Score[Score and resources]
  Engine --> Planner[Performance planner]
  Engine --> Production[Production renderer]
  Planner --> Voice[Voice]
  Production --> Voice
  Production --> Instruments[Instrument models]
  Production --> Mix[Stage and room]
```

The two hosts share score interpretation and rendering through the engine.

| Module | Responsibility and interface |
| --- | --- |
| [Native command](../../crates/cli/) and [Wasm adapter](../../crates/wasm/) | Translate command arguments and files or worker messages and buffers into the same engine requests. Return diagnostics, plans and audio to the host. |
| [Engine](../../crates/engine/) | Resolve phrases, fit singers and render previews or short ensemble mixes. A session reuses a phrase packet only when its inputs, position, performance, tempo and incoming random streams match. It restores the outgoing streams before continuing. |
| [Engine score module](../../crates/engine/src/score/) | `read_score` maps [ABC](../../crates/engine/src/score/abc/) and [MusicXML or MXL](../../crates/engine/src/score/musicxml/) to exact parts and lyrics ([design](../decisions/0036-native-score-readers.md)). |
| [Production](../../crates/production/) | Synthesise dry stems once, place them on stage and optionally apply room reflections. Native recording takes the stems and master from the same pass as live mixing. |
| [Instruments](../../crates/instruments/) | Propagate two string polarisations and drive body resonances. Strings, [drum](../../crates/instruments/src/bodhran.rs), [whistle](../../crates/instruments/src/whistle.rs) and [reeds](../../crates/instruments/src/pipes.rs) share filters and sample placement. |

Keep the existing voice, fitting and room libraries. Introduce each new crate when its first caller needs the boundary. During migration the Python implementation supplies comparison results until its callers switch and fixtures preserve the evidence.

## Structure

The build is a pipeline of files. The selected production identifies the score, diction and performance data.

```mermaid
flowchart LR
  song[songs/] --> performance
  accents --> diction
  singers --> diction
  diction --> performance
  performance -->|perf.json| voice
  performance -->|score.json| band
  performance -->|production-timeline.json| mix
  performance -->|shared timing and controls| page
  diction --> voice
  voice -->|voice.wav| mix
  band -->|stems| mix
  mix -->|song.flac| page
  film --> page
  page --> html[dist/bide_version.html]
```

Caption: data and modules feed one another through files in `build/`, ending in a single page.

## Behaviour

`make package` renders Wild Rover first and keeps its mix in `build/wild-rover.wav` for the standalone lossless FLAC. It renders Danny Boy second so that the film stages and developer export use Danny Boy's controls and audio. Ordinary verification runs the same stages on the ten-second Row Home production and writes the test package to `build/verification/`. The diagram follows the Danny Boy page build. Each stage reads the previous stage's files in `build/` and writes its own.

```mermaid
sequenceDiagram
  participant M as make package
  participant P as concert-perform
  participant V as concert-sing
  participant B as concert-band
  participant X as concert-mix + concert-flac
  participant T as concert-timeline + concert-page
  M->>P: check the score, plan the performance, and run preflight
  P-->>M: plan-check.json and, if accepted, score.json, perf.json, production-timeline.json
  M->>V: render every line with personas
  V-->>M: build/voice.wav
  M->>B: render the band in the song's key
  B-->>M: build/stem_*.wav
  M->>X: mix, then encode
  X-->>M: build/song.flac
  M->>T: film code and song into one page
  T-->>M: dist/bide_version.html
```

Caption: one build, stage by stage, with the files each stage hands on.

## Modules

### Song data

A song supplies written melody, lyrics and harmony, a lexicon in lexical-set notation and a performance definition. The [Danny Boy production](../../songs/danny-boy/production.json) selects these inputs from the [song folder](../../songs/danny-boy/), along with the singer, accent, transposition and cues. See [decision 0007](../decisions/0007-songs-and-singers-in-folders.md) and [description model](description/model.md).

### Singers

[Profiles](singer-profile.md) in [singers/](../../singers/) define cast voices. [Python](../../src/concert/diction/singer.py) and the [shared Rust resolver](../../crates/engine/src/preview/singer.rs) apply the profile and phrase persona before synthesis ([0020](../decisions/0020-measurable-singer-profiles.md), [0007](../decisions/0007-songs-and-singers-in-folders.md)).

### Accents

An accent maps English lexical sets and consonants to renderable phones in `accents/<name>.json`. Complete profiles can declare the English inventory so the loader rejects omitted categories. Liverpool and supraregional southern Irish English use this inventory. Song lexicons map individual words to those categories. Decisions: [0008](../decisions/0008-accent-plug-in.md), [0009](../decisions/0009-goat-monophthong.md). Code: [accents/](../../accents/).

### Score

The [structure planner](../../crates/engine/src/structure.rs) derives phrases and the lead clock. The [cast planner](../../crates/engine/src/performance.rs) times selected words and cues.

Native [production checking](production-parity.md#authored-requests) and the editor catalogue share the Rust score reader. Python uses abc2xml and music21. Both expose parts, bars, notes, lyric syllables, marks, chord symbols and exact `bar:offset` coordinates for diagnostics. The project interprets chord spellings and degrees. `write_musicxml(score, path)` exports the underlying notation, including details outside the metric interface. The [score check](description/model.md#score) reports findings before rendering. The audio build checks the production score before rendering. Decisions: [0016](../decisions/0016-score-format.md), [0017](../decisions/0017-chord-symbols.md), [0026](../decisions/0026-abc2xml-distribution.md). Code: [src/concert/score/](../../src/concert/score/).

### Production

`concert` exposes the production workflow through `check`, `plan`, `audition`, `render`, `remix` and `export`. The production planner supplies resolved vocal and instrumental controls before synthesis. A short audition synthesises one selected phrase and can mix verified excerpts of unchanged stems. `make audio` calls the same renderer through `concert-render`. The production build records the resources and tracks needed for remix and export. The production loader resolves named resources and the cast assigns performers to parts on a shared clock. The authoring checks validate settings against the versioned schema, attach source locations to cross-file findings and report resolved resources and cast in the terminal or JSON. Code: [src/concert/performance/](../../src/concert/performance/). The audio renderer plans the lead, renders each selected performer and passes their stems and stage positions to the mix. The performance resolves declared cues and writes `build/production-timeline.json`. The mix uses the resolved effect cues. The film adapter uses the duration, word timings and performance controls. See [description model](description/model.md#production-timeline) and [decision 0024](../decisions/0024-production-timeline.md).

### Tempo map

Hides how metric time becomes seconds. The performance builds a piecewise-linear map in eighth notes, with knots for the vocal notes, rests and instrumental passages. `build/score.json` carries the map and the resolved voice score. Versioned documents use quarter-note units at the authoring boundary. The production input loader converts them to the internal clock units used by the band and the timeline. Written cue targets also project through the lead’s score positions to account for inserted sections. Decision: [0018](../decisions/0018-metric-clock.md). Code: [src/concert/tempo/](../../src/concert/tempo/).

### Diction

The [shared engine](performance/sung-words.md) resolves words and stress before emphasis and musical accent. Native cast events select the catalogue. The offline worker uses one vocal plan for inspection and playback. A separate worker validates imports.

Hides the song-neutral language rules: turning lexicon words into sung syllables through an accent (`lexicon`), the connected-speech catalogue and its rule functions (`connected`, `connected_speech.json`), the experiment switches read from `BIDE_LEGATO` (`opts`) and singer loading (`singer`). Interface: functions called by the performance and the voice. Code: [src/concert/diction/](../../src/concert/diction/).

### Performance

Hides the score and how a human performs it. `score` resolves the declared score, pronunciation and phrase settings onto one tempo map. `perform` (`concert-perform`) turns the score into a performance: glides, scoops, late and varied vibrato, breaths, rubato, and vocal compromises selected using the cast singer’s fitted shapes and the accent, singer and performance [permissions](performance/feasibility.md#permission-layers). The [preflight check](performance/feasibility.md#shortfall) measures the completed plan before synthesis. Interface: `build/plan-check.json` for unresolved shortfalls and remedies, `build/reductions.json` for the selected compromises, `build/score.json`, `build/perf.json` (control tracks at 200 Hz, phoneme segments, breaths) and `build/production-timeline.json` for shared cues. Code: [src/concert/performance/](../../src/concert/performance/). The [rule layer](description/model.md#performance-rules) uses vocal notation, weights, mood presets and overrides to set interpretation before the tempo map and tracks are built ([decision 0019](../decisions/0019-performance-rules.md)).

### Prosody editor

The [offline editor](../../src/concert/prosody/) owns selection, history and portable edits. The worker plans both comparisons and reports boundaries, vowel budgets and stress. The [proposed interaction of singer and direction](expression/design.md) is deferred. [Research](../expressive-singing-research.md) stays outside builds and releases. Version 2 saves complete ruler positions with the score. Version 3 also supports sparse edits and articulation. The Python adapter reads ruler edits. The [embedded engine](../../crates/engine/) previews bundled singers and the Row Home mix using compiled voices, guide choices and authored sources.

The [assignment module](../../crates/engine/src/assignment/) partitions written spans for the shared planner. The [performance map](performance/performance-map.md) describes its interface, editor history and [decision](../decisions/0039-sung-assignments.md). Version 4 carries the cast. Local saves add history and selection.

### Offline HTML assembly

The film and editor have separate source templates, with a shared Jinja2 page shell and local asset inlining. The film template declares the playback scripts and receives base64 audio. The editor template declares its component, song controller, stylesheet and worker; it embeds score catalogues, authored resources, compiled voices and the compressed Wasm engine. Packaging writes one versioned HTML file for each. See [decision 0029](../decisions/0029-offline-html-assembly.md). Code: [src/concert/page/](../../src/concert/page/).

### Voice

Hides the physics of the singing voice. See [voice model](voice-model.md). Entry point `concert-sing` renders lines or the whole song to a WAV file, with `--persona` for the cast singer and declared persona overlays and `--singer` for a plain profile. Interface: `build/perf.json` and `build/<singer>/shapes.json` in, `build/voice.wav` out; a render without `--persona` or `--singer` uses the `baritone` shapes. `concert-fit --singer <name>` fits the singer's vowel and approximant shapes from `singers/<name>/targets.json` into `build/<name>/shapes.json`, before the voice is rendered ([decision 0023](../decisions/0023-shapes-fitted-per-singer.md)). Code: [src/concert/voice/](../../src/concert/voice/).

The [Rust vocal renderer](../../crates/voice/) runs the audio-rate source, waveguide, resampler and loudness response in a native process and a WebAssembly worker. It prepares acoustic controls from resolved phonemes and replans selected-line timing edits against saved performance tracks in the offline audition editor. Both hosts can assemble the lead stem from prepared phrase packets on the production clock, including the same per-phrase microphone filter as the Python voice stage. See [vocal parity](vocal-parity.md) for the inputs and checks. The standard production command still uses the Python engine.

### Band

Hides how instruments play and sound. The band reads the declared parts through the score module. The player models resolve dynamics, attacks, rolls and performance overrides against the shared tempo map. Reusable instrument instances supply tuning, body or resonator parameters to the physical models. The band renderer takes a timed arrangement, a pitch shift and an output directory. `concert-band` reads the production definition and the timing in `build/score.json` and writes stems and cue events into `build/`. The [description model](description/model.md) explains the inputs. Code: [src/concert/band/](../../src/concert/band/). Decision: [0019](../decisions/0019-performance-rules.md).

The [player](../../crates/engine/src/production/player.rs) folds ties, plans bow and whistle at 441 Hz and pipe pressure at 100 Hz. Native and Wasm share [profiles](../../crates/engine/src/production/plucked.rs). [Bow](../../crates/instruments/src/bow.rs) and pluck share a bridge per musician. The [mixer](../../crates/production/) sums tails by role before placement, room and mastering. The [harp host](../../crates/harp/) accepts legacy packets and stereo hand positions.

### Mix

Hides how the parts become one recording: a linear stereo mix with slow gains, direct stem placement and an optional stone-chapel room (`mix`, `room`; `concert-mix`), and a pure-Python FLAC encoder that requantises gently when the file must fit a size limit (`flac`; `concert-flac`). The mixer takes a voice file, stem directory, duration, [mix settings](description/model.md#mix-settings) and optional effect timing. The audio build takes its duration and the declared effect timings from the resolved timeline, then writes `build/mix.wav` and `build/report.json`. The page build encodes the mix as `build/song.flac`. Code: [src/concert/mix/](../../src/concert/mix/).

The [room renderer experiment](../../crates/room/) builds the same Rust functions into a native executable and a WebAssembly module hosted in a browser worker. Both hosts decode captured 44.1 kHz stem slices and resolved room settings, then return planar stereo reflections or tails in binary64. The Python mixer serves as the reference. Benchmark packaging and transfer sit outside the timed DSP boundary. See [room processor parity](room-parity.md) for the boundary, measurements and reproduction commands.

### Film

Hides how the picture is drawn: a WebGL2 and Canvas2D engine that paints pastel, pencil and graphite on toothy paper, with a 2D fallback when WebGL2 is missing; poseable people; places, weather and the red thread; handwriting; 19 scenes; and the player, whose clock is the song. Interface: the `BIDE` global; see [film](film/index.md). `film/dev.html` opens the film without sound, for development. The JavaScript profile does not apply here ([decision 0012](../decisions/0012-film-exception.md)). Code: [film/](../../film/).

### Page assembly

Hides how the film and song become one self-contained page with nothing fetched. `build` (`concert-page`) inlines the film code and the song (as base64 FLAC), and writes the version (`--version`, which `make package` takes from `VERSION_TAG`) as visible text in the page shell ([decision 0014](../decisions/0014-version-on-page.md)). `timeline` (`concert-timeline`) projects the shared timing and controls into `build/timeline.json` and `build/timeline.js`. Interface: `build/` in, one HTML file out. Code: [src/concert/page/](../../src/concert/page/).

### Review and capture tools

- `concert-preflight <build dir>` ([src/concert/review/](../../src/concert/review/)): a read-only review of a render against the voice's physical limits (pitch against F1, harmonic spacing, presence, level over the band, consonant energy) per vowel nucleus. Writes no audio; writes its rows to `preflight_rows.json` in the build directory.
- `concert-feasibility <build dir>` ([src/concert/performance/](../../src/concert/performance/)) reads the vocal plan and fitted shapes, samples the model's gestures and writes one row of measurements per syllable to `feasibility.json`. See [performance feasibility](performance/feasibility.md).
- Capture ([src/concert/capture/](../../src/concert/capture/)) hides how the film is drawn in a headless browser: `film/dev.html` open in Chromium through Playwright at 1920×1080, with SwiftShader where there is no GPU.
  - `concert-shot` draws chosen times (`--at`, `--strip`) or test sheets (`--fn`, `--k`) as one captioned contact sheet, JPEG or PNG.
  - `concert-record out.mp4 song.flac [--from s] [--to s]` draws every drawing in order and streams it as JPEG to ffmpeg, which writes 1920×1080 H.264 at 24 fps (each drawing held for two frames) with the song as AAC ([decision 0011](../decisions/0011-ffmpeg-video-export.md)). `make export` runs it over the whole film into `build/bide.mp4`.

### Repository checks

Hides the repository's own rules: the documentation check (`doccheck`), the release tag check (`tagcheck`) and the Baseline check of the built page (`baselinecheck`). `baselinecheck` splits the page into its markup, styles and scripts and runs ESLint over them with the Baseline rule of each language, from the pinned Node toolchain and configuration in [baseline/](../../baseline/) ([decision 0013](../decisions/0013-browser-target.md), [decision 0022](../decisions/0022-baseline-exceptions.md)). Interface: command-line programs run by `make docs-check`, `make verify` and the release workflow. Code: [src/repochecks/](../../src/repochecks/).

## Target platforms

One platform: evergreen browsers, desktop and mobile, at Baseline 2025. See [platforms](platforms.md) and [decision 0013](../decisions/0013-browser-target.md).
