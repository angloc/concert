---
type: architecture
title: Architecture
description: The modules of Concert, the design decision each one hides, its interface and code, and how a build flows from score to one HTML page.
---

# Architecture

Concert renders a score with a physical model of a singing voice and modelled instruments. For *Danny Boy*, it combines the mix and a hand-drawn film in one HTML file that plays offline. Every random choice is seeded, so a build is reproducible byte for byte.

The root [Cargo workspace](../../Cargo.toml) contains the [Rust packages](../../crates/). The [singer compiler](../../crates/fit/) calibrates voices and the [production renderer](../../crates/production/) combines prepared parts. The [verification harness](../../benchmarks/rust_verify.py) discovers workspace members and binaries through locked Cargo metadata.

During verification, Make runs the instrumented singer compiler for baritone and soprano-2 before packaging. Its two voice files join the six ordinary fits in the editor and the byte comparisons against approved calibrations. The harness merges the two fresh profiles with the native test and playback profiles using the matching fitter executable. The room unit tests run in this instrumented suite and remain available separately through `make room-verify`. Release builds use the ordinary compiler.

The native application and the editor share [authored schemas and model data](../../shared/). Independent [tools](../../tools/) build pages from [web assets](../../web/) and check output against [preserved comparisons](../../tests/fixtures/parity/README.md).

The [Rust runtime decision](../decisions/0034-rust-application-runtime.md) assigns musical operations to a shared library.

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

Both hosts use one engine for scores and audio.

| Module | Responsibility and interface |
| --- | --- |
| [Native command](../../crates/cli/) and [Wasm adapter](../../crates/wasm/) | Adapt host requests to the shared engine. Native [manifest publication](../../crates/cli/src/check/manifest.rs) records mixer settings and hashes WAV buffers before publishing the report. |
| [Engine](../../crates/engine/) | Resolve phrases, fit singers and render previews or ensemble mixes. A session reuses a phrase packet only when its inputs, position, performance, tempo and incoming random streams match. It restores the outgoing streams before continuing. |
| [Engine score module](../../crates/engine/src/score/) | `read_score` maps [ABC](../../crates/engine/src/score/abc/) and [MusicXML or MXL](../../crates/engine/src/score/musicxml/) to exact parts and lyrics ([design](../decisions/0036-native-score-readers.md)). |
| [Production](../../crates/production/) | Mix [cast tracks](performance/audition-evidence.md#cast-overrides) with shared gain, room and master. |
| [Instruments](../../crates/instruments/) | Two string polarisations drive body resonances. Strings, [drum](../../crates/instruments/src/bodhran.rs), [whistle](../../crates/instruments/src/whistle.rs), [reeds](../../crates/instruments/src/pipes.rs) and [footfalls](../../crates/instruments/src/footfalls.rs) share filters and sample placement. |

## Conversational authoring

The [ReCLI plug-in](../i34-specification.md) is **not yet built**. [Decision 0043](../decisions/0043-recli-authoring.md) keeps the [native command](../../crates/cli/) as the musical interface. The [CLI audit](cli-audit.md) records the verified boundary.

The assistant uses ReCLI's existing MCP tools to reach the same native command as a local user.

```mermaid
flowchart TD
    Client[Assistant] -->|MCP| Host[ReCLI]
    Host -->|authorised execution| Sandbox[User sandbox]
    Sandbox -->|read| Skills[Installed skills and references]
    Sandbox --> CLI[Concert CLI]
    CLI --> Engine[Shared engine]
    Engine -->|read| Resources[Installed resources]
    Sandbox --> Files[Private workspace]
    CLI --> Files
```

| Owner | Responsibility and interface |
| --- | --- |
| Assistant and [Concert skills](../../skills/) | Interpret the brief, choose a procedure and explain the proposed edits. Skills refer to the [operator guide](../user/README.md) and formats. They grant no privileges. |
| [ReCLI](https://github.com/angloc/recli/blob/main/docs/architecture.md) | Authenticate the caller, isolate workspaces, limit commands and jobs, and transfer files. Its [plug-in registry](https://github.com/angloc/recli/tree/main/scripts/deploy/plugins) owns installation. The Concert registration is not yet built. |
| [Native distribution](../../tools/concert_tools/distribution.py) | Package the same static command used for production with a read-only resource tree. Reuse the editor’s calibrated voices. The [resolver](../../crates/cli/src/check/) reads explicit roots, `CONCERT_PATH` and adjacent data. The packaged binary has no build-directory fallback. See the [installation layout](../installer/README.md). |
| User workspace | Store the authoritative production and its authored dependencies, including local resource overrides and named alternatives. Keep generated plans, auditions, takes and exports separate. Treat uploaded material as data. Only transfer requested files. |

A proposed change stays separate until the listener chooses it.

```mermaid
sequenceDiagram
    participant A as Assistant
    participant R as ReCLI
    participant C as Concert CLI
    A->>R: Inspect selected production
    R->>C: Check and plan
    C-->>R: Plan and resource paths
    R-->>A: Resolved files and musical locations
    A->>R: Stage a separate candidate
    R->>C: Validate candidate
    alt Invalid
        C-->>R: Diagnostic
        R-->>A: Report issue, original intact
    else Valid
        R->>C: Audition or queue a render
        C-->>R: Files and completion status
        R-->>A: Comparison files for listener
        A->>R: Retain selected inputs after checking for changes
    end
```

No musical state depends on a running process. A new session reads the files again. If a source changed during review, reopen it before applying a choice. Absolute paths in a take manifest are local to that recording. Move the authored inputs and regenerate the take on a new host.

## Structure

The build is a pipeline of files. The selected production identifies the score, diction and performance data.

```mermaid
flowchart LR
  song[songs/] --> native[Native renderer]
  singers --> native
  instruments --> native
  native -->|mix.wav| encoder[Tagged FLAC encoder]
  native -->|manifest.json| timeline[Film adapter]
  timeline --> page
  encoder -->|song.flac| page
  encoder --> download[Lossless download]
  film --> page
  page --> html[dist/bide_version.html]
```

## Behaviour

`make package` keeps the Wild Rover master in `build/wild-rover.wav` for lossless encoding. It records Danny Boy with `--film` and keeps the master in `build/film.wav`. The adapter reads the same take’s manifest before Make discards the temporary tracks. Ordinary verification uses one ten-second native Row Home take for both outputs.

## Modules

### Song data

A song supplies written melody, lyrics and harmony, a lexicon in lexical-set notation and a performance definition. The [Danny Boy production](../../songs/danny-boy/production.json) selects these inputs from the [song folder](../../songs/danny-boy/), along with the singer, accent, transposition and cues. See [decision 0007](../decisions/0007-songs-and-singers-in-folders.md) and [description model](description/model.md).

### Singers

[Profiles](singer-profile.md) in [singers/](../../singers/) define cast voices. The [shared Rust resolver](../../crates/engine/src/preview/singer.rs) applies the profile and phrase persona before synthesis ([0020](../decisions/0020-measurable-singer-profiles.md), [0007](../decisions/0007-songs-and-singers-in-folders.md)).

### Accents

An accent maps English lexical sets and consonants to renderable phones in `accents/<name>.json`. Complete profiles can declare the English inventory so the loader rejects omitted categories. Liverpool and supraregional southern Irish English use this inventory. Song lexicons map individual words to those categories. Decisions: [0008](../decisions/0008-accent-plug-in.md), [0009](../decisions/0009-goat-monophthong.md). Code: [accents/](../../accents/).

### Score

The [structure planner](../../crates/engine/src/structure.rs) derives phrases and the lead clock. The [cast planner](../../crates/engine/src/performance.rs) times selected words and cues.

The [direct readers](../../crates/engine/src/score/) convert ABC, MusicXML and MXL into one score for checking, planning and the editor catalogue. See [decision 0036](../decisions/0036-native-score-readers.md).

### Production

The [native CLI](../../crates/cli/) drives `concert` and `make audio`. Planning supplies the editor’s active lines and notation. Planning and rendering share one timeline for inserted rests.

The native planner applies [seeded variation](../../crates/engine/src/variation.rs) before synthesis. [Native remix](../../crates/cli/src/check/manifest.rs) resolves the cast from saved paths, verifies inputs and WAV hashes, mixes dry PCM and publishes the manifest last. [Export](../../crates/cli/src/check/export.rs) shares those checks for the master and stages the FLAC beside its destination. Each pass starts from the recorded stage. Band gain affects ducking and playback. Room gain scales early and late sends. The lead’s performed cues time the extra doubles and reverb, and the stereo fade before loudness measurement.

The film adapter uses actual lead phone spans, pitch and level from the [renderer](../../crates/engine/src/production.rs). Its duration follows the master frame count. The [editor document reader](../../crates/cli/src/check/edits.rs) validates the written catalogue before handing timing and pronunciation to the same preview as the worker. Accompanied auditions reuse the remix input checks and crop stems at the preview’s breath onset. See the [description model](description/model.md#production-timeline) and [decision 0024](../decisions/0024-production-timeline.md).

### Tempo map

The [timing module](../../crates/engine/src/timing.rs) maps metric positions to seconds for the shared performance timeline.

### Diction

The [shared engine](performance/sung-words.md) resolves words and stress before emphasis and musical accent. Native cast events select the catalogue. The offline worker uses one vocal plan for inspection and playback. A separate worker validates imports.

The [diction module](../../crates/engine/src/diction.rs) resolves written words and pronunciation choices into sung syllables.

### Performance

The [interpreter](../../crates/engine/src/interpretation.rs) combines notation and [performance rules](description/model.md#performance-rules) with authored overrides. The [expression module](../../crates/engine/src/expression.rs) supplies vocal controls.

### Prosody editor

The [offline editor](../../web/prosody/) owns selection, history and portable edits. The worker plans both comparisons and reports boundaries, vowel budgets and stress. The [proposed interaction of singer and direction](expression/design.md) is deferred. [Research](../expressive-singing-research.md) stays outside builds and releases. The [editor format](../user/formats-v1.md#offline-pronunciation-edits) stores sparse edits against one cast revision. Standalone timing exports carry the score for use outside the bundle. The [embedded engine](../../crates/engine/) previews bundled singers and the Row Home mix using compiled voices, guide choices and authored sources.

The [assignment module](../../crates/engine/src/assignment/) partitions written spans for the shared planner. The [performance map](performance/performance-map.md) describes its interface, editor history and [decision](../decisions/0039-sung-assignments.md). Version 4 carries the cast. Local saves add history and selection.

### Offline HTML assembly

The film and editor have separate source templates, with a shared Jinja2 page shell and local asset inlining. The film template declares the playback scripts and receives base64 audio. The editor template declares its component, song controller, stylesheet and worker; it embeds score catalogues, authored resources, compiled voices and the compressed Wasm engine. Packaging writes one versioned HTML file for each. See [decision 0029](../decisions/0029-offline-html-assembly.md). Code: [tools/concert_tools/page/](../../tools/concert_tools/page/).

### Voice

The [voice model](voice-model.md) turns phoneme gestures and control tracks into a dry vocal stem.

The [Rust vocal renderer](../../crates/voice/) runs the audio-rate source, waveguide, resampler and loudness response in a native process and a WebAssembly worker. It prepares acoustic controls from resolved phonemes and replans selected-line timing edits against saved performance tracks in the offline audition editor. Both hosts can assemble the lead stem from prepared phrase packets on the production clock, including the same per-phrase microphone filter as the Python voice stage. See [vocal parity](vocal-parity.md) for the inputs and checks. Rust verification replays [preserved packets and binary64 waveforms](../../tests/fixtures/parity/README.md).

### Band

Hides how instruments play and sound. The band reads the declared parts through the score module. The player models resolve dynamics, attacks, rolls and performance overrides against the shared tempo map. Reusable instrument instances supply tuning, body or resonator parameters to the physical models. See [instrument models](../../crates/instruments/) and the [description model](description/model.md).

The [player](../../crates/engine/src/production/player.rs) folds ties, plans bow and whistle at 441 Hz and pipe pressure at 100 Hz. Native and Wasm share [profiles](../../crates/engine/src/production/plucked.rs). [Bow](../../crates/instruments/src/bow.rs) and pluck share a bridge per musician. The [mixer](../../crates/production/) sums tails by role before placement, room and mastering. The [harp host](../../crates/harp/) accepts legacy packets and stereo hand positions.

### Mix

The [production mixer](../../crates/production/) combines the voice and stems with slow gains, placement, optional effects and a stone-chapel room. It takes the duration and effect timing from the resolved timeline. The separate [page encoder](../../tools/concert_tools/flac.py) tags the lossless download and requantises the embedded song to fit 9,000,000 bytes. Native export stays lossless.

The [room renderer experiment](../../crates/room/) builds the same Rust functions into a native executable and a WebAssembly module hosted in a browser worker. Both hosts decode captured 44.1 kHz stem slices and resolved room settings, then return planar stereo reflections or tails in binary64. Verification uses saved Python outputs for seeded inputs. Benchmark packaging and transfer sit outside the timed DSP boundary. See [room processor parity](room-parity.md) for the boundary, measurements and reproduction commands.

### Film

Hides how the picture is drawn: a WebGL2 and Canvas2D engine that paints pastel, pencil and graphite on toothy paper, with a 2D fallback when WebGL2 is missing; poseable people; places, weather and the red thread; handwriting; 19 scenes; and the player, whose clock is the song. Interface: the `BIDE` global; see [film](film/index.md). `film/dev.html` opens the film without sound, for development. The JavaScript profile does not apply here ([decision 0012](../decisions/0012-film-exception.md)). Code: [film/](../../film/).

### Page assembly

Hides how the film and song become one self-contained page with nothing fetched. `build` (`concert-page`) inlines the film code and the song (as base64 FLAC), and writes the version (`--version`, which `make package` takes from `VERSION_TAG`) as visible text in the page shell ([decision 0014](../decisions/0014-version-on-page.md)). `timeline` (`concert-timeline`) projects the shared timing and controls into `build/timeline.json` and `build/timeline.js`. Interface: `build/` in, one HTML file out. Code: [tools/concert_tools/page/](../../tools/concert_tools/page/).

### Capture tools

- Capture ([tools/concert_tools/capture/](../../tools/concert_tools/capture/)) hides how the film is drawn in a headless browser: `film/dev.html` open in Chromium through Playwright at 1920×1080, with SwiftShader where there is no GPU.
  - `concert-shot` draws chosen times (`--at`, `--strip`) or test sheets (`--fn`, `--k`) as one captioned contact sheet, JPEG or PNG.
  - `concert-record out.mp4 song.flac [--from s] [--to s]` draws every drawing in order and streams it as JPEG to ffmpeg, which writes 1920×1080 H.264 at 24 fps (each drawing held for two frames) with the song as AAC ([decision 0011](../decisions/0011-ffmpeg-video-export.md)). `make export` runs it over the whole film into `build/bide.mp4`.

### Repository checks

Hides the repository's own rules: the documentation check (`doccheck`), the release tag check (`tagcheck`) and the Baseline check of the built page (`baselinecheck`). `baselinecheck` splits the page into its markup, styles and scripts and runs ESLint over them with the Baseline rule of each language, from the pinned Node toolchain and configuration in [baseline/](../../baseline/) ([decision 0013](../decisions/0013-browser-target.md), [decision 0022](../decisions/0022-baseline-exceptions.md)). Interface: command-line programs run by `make docs-check`, `make verify` and the release workflow. Code: [tools/repochecks/](../../tools/repochecks/).

## Target platforms

One platform: evergreen browsers, desktop and mobile, at Baseline 2025. See [platforms](platforms.md) and [decision 0013](../decisions/0013-browser-target.md).
