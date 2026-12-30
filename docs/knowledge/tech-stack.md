---
type: reference
title: Tech stack
description: The language, runtime and tools chosen for each component of Concert, with one line on why.
---

# Tech stack

| Component | Choice | Why |
| --- | --- | --- |
| Reference performance, voice, band and mix | Python 3.13, standard library | `concert-reference` supplies offline experiments and fixture capture. Rust checks read the [saved outputs](../../tests/fixtures/parity/README.md) and share the [PCM writer](../../tools/concert_tools/wav.py) with the reference harp check. The film takes timing from the native manifest. |
| Production, room, vocal and harp renderers | Rust in a root Cargo workspace, built natively and as WebAssembly in a browser worker | One DSP implementation runs on both hosts. The short reference checks cover the complete original and revised stereo mix, its individual stages and edited phrases. |
| Native remix | Rust with the shared production mixer and SHA-256 | Verify inputs and reuse the recorded PCM with the same balance, cue-driven room changes, fades and mastering as a render. |
| Native export | Rust `flacenc` with default features disabled, `tempfile` for atomic replacement and `claxon` for tests | Encode without Python or external executables. An independent decoder checks PCM and stream metadata. |
| Native production checks | Rust `jsonschema` without network or file retrieval, ordered `serde_json` objects and `unicode-normalization` | Embed the [authored schema](../../shared/schema/authored-v1.schema.json), retain cast order and interpret composed and combining guide marks alike. |
| Written score model | Shared Rust module with checked rational arithmetic | Preserve exact quarter notes on both hosts until performance timing is chosen ([decision 0038](../decisions/0038-exact-score-time.md)). |
| Score interchange | Direct ABC and partwise MusicXML in Rust, with a bounded XML tree and in-memory ZIP and DEFLATE decoding | Keep exact coordinates and original byte ranges offline. The Python production and export path retains abc2xml and music21 for comparison ([decision 0036](../decisions/0036-native-score-readers.md)). |
| Review tooling (`concert-preflight`) | Python with numpy and scipy | Spectral measures over whole renders; review only, never part of the build |
| Film and player | Plain JavaScript, WebGL2 and Canvas2D, in one HTML file | Runs offline in any current browser with nothing fetched |
| Offline HTML assembly | [Python tools](../../tools/concert_tools/page/) and Jinja2 | Shared HTML layout and local resource inlining for the film and editor ([decision 0029](../decisions/0029-offline-html-assembly.md)) |
| Song inside the page | Base64 FLAC | [`concert-flac`](../../tools/concert_tools/flac.py) tags the lossless download and requantises the embedded track to fit 9,000,000 bytes. Native export preserves master PCM. |
| Capture tools (`concert-shot`, `concert-record`) | Python with Playwright driving headless Chromium | Draws the film frame by frame for stills and video, in the same language as the rest of the tooling ([decision 0021](../decisions/0021-capture-in-python.md)) |
| Video encoding | FFmpeg, the static build that `imageio-ffmpeg` ships and the lock file pins | Runs on Linux and in CI, with libx264 and AAC ([decision 0011](../decisions/0011-ffmpeg-video-export.md)) |
| Python environment | uv with a committed lock file | Python profile |
| Browser end-to-end tests | pytest and Playwright in Chromium, Firefox and WebKit, with a private PulseAudio null sink so that headless Firefox can play | One test suite drives the three engines that stand for the evergreen browsers ([decision 0013](../decisions/0013-browser-target.md)) |
| Baseline check of the page | ESLint with eslint-plugin-baseline-js, @eslint/css and @html-eslint, on Node pinned by `.node-version` and `baseline/package-lock.json` | Each plugin's `use-baseline` rule reads web-features, the data behind Baseline, for its language |
| Repository checks | Python: PyYAML, markdown-it-py, packaging | Established parsers for frontmatter, Markdown and version strings |
| Python dependency audit | pip-audit with [Decision 0042](../decisions/0042-temporary-pillow-exception.md) | Inspect the full report and expire the Pillow exception on a reported fix or 22 January 2027 UTC. |
| Rust coverage | Rust compiler and its pinned LLVM tools | Initial calibration, native unit tests and reference runs share a 95% Rust line coverage gate. Chromium exercises the WebAssembly builds. |
| JavaScript coverage | Vitest and its V8 provider, using Node and Chromium | Statement coverage of the editor, benchmark hosts and repository tooling has its own 95% floor. |
| Build interface | Make | Policy |
