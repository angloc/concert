# Concert

Concert turns written scores and lyrics into performances with modelled voices and instruments. Its production of *Danny Boy* pairs the music with a hand-drawn film in one offline HTML file lasting 2 minutes 32 seconds.

Download `bide_<version>.html` from the [releases page](https://github.com/angloc/concert/releases), open it in a current browser, press the ball of red wool, sound on.

The same release packages *The Wild Rover* as `wild-rover_<version>.flac`, a lossless audio download. It also includes `prosody-editor_<version>.html`, the offline production editor for syllable timing, dynamics, singer previews and the complete *Row Home* voice-and-harp mix.

For x86-64 Linux, [install the native command](docs/installer/README.md) from `concert_<version>_linux_amd64.zip`. It includes voices, instruments, example songs and the [Concert entry skill](skills/concert/SKILL.md).

![Her hand and his, parting](docs/s2.jpg)

## What it is

The singer is a woman, middle-aged in the first verse, ageing through the second, and singing from the grave in the last lines. The song is in G major, four semitones above the original E flat, and the band moves with her.

| part | how | where |
|---|---|---|
| **voice** | a vocal tract simulated as a tube of air: glottis, throat, mouth, nose and lips, moved by a jaw, a tongue, lips and a velum | `crates/voice/` |
| **singers, accent, song** | singer profiles, an Irish accent over lexical sets, the Danny Boy score, lexicon and production | `singers/`, `accents/`, `songs/` |
| **performance** | melody, words, connected speech, breaths, vibrato, rubato, loudness | `crates/engine/` |
| **band** | a plucked-string harp, bowed strings, a low whistle and far-off pipes, all modelled | `crates/instruments/` |
| **mix** | a stone room, ducking, loudness and the page FLAC encoder | `crates/production/`, `tools/concert_tools/flac.py` |
| **film** | a WebGL2 engine that repaints every sheet in pastel, pencil and graphite on toothy paper, 12 drawings a second | `film/engine.js` |
| **people and places** | poseable drawings of a mother and her son across a lifetime; glens, weather, a cottage, a thorn tree, the red thread | `film/cast.js`, `film/world.js` |
| **19 shots** | staged and timed to the sung words, lyrics handwritten as they are sung | `film/scenes/` |

No text-to-speech, no samples, no recordings, no machine-learning model, no fonts, no images, no CDN. The page makes no network request.

## The story

A mother knits a red scarf for her son. He leaves, and it unravels one red thread behind him across the glens. She keeps the other end all her life. When he is old he follows it home, to a stone under a thorn tree. Under the earth she still holds the end of it.

The thread is the pencil line itself: the first mark on the paper and the last one.

| | |
|---|---|
| ![](docs/s3.jpg) | ![](docs/s4.jpg) |
| ![](docs/s5.jpg) | ![](docs/s6.jpg) |
| ![](docs/s7.jpg) | ![](docs/s8.jpg) |

## Keys

Space pauses. Left and right skip five seconds. R restarts. F is fullscreen. M mutes. A screen reader hears what each key did.

The page shows its version in the bottom right-hand corner.

## Developing

The Rust workspace in `crates/` supplies the standalone application and the embedded editor engine. Python tools in `tools/` assemble pages, capture playback and check the repository. Verification replays [preserved comparisons](tests/fixtures/parity/README.md) without installing the former application.

Run `make native-cli` to build `build/editor-engine/release/concert`. Use it directly or through `uv run concert` (set `CONCERT_NATIVE` to select another binary). Use `build/editor-engine/release/concert catalogue SCORE` to inspect ABC, MusicXML or MXL and `build/editor-engine/release/concert check PRODUCTION --json` to check the whole cast without Python. [Native recording](docs/user/formats-v1.md#native-recording) supports up to four minutes with [section selection](docs/user/formats-v1.md#selecting-sections), [seeded variation](docs/user/formats-v1.md#seeded-variation) and [timing and loudness](docs/user/formats-v1.md#timing-and-loudness) for each singer and instrumentalist. [Footfalls](docs/user/formats-v1.md#footfalls) follow the performance clock independently. Each native take includes a [build manifest](docs/user/formats-v1.md#native-build-manifest) with input and WAV checksums. Use [native remix](docs/user/formats-v1.md#native-remix) to adjust balance and seating, change the room at a cue or fade out without recording the performers again. [Native export](docs/user/formats-v1.md#native-export) saves the current master as lossless FLAC. See [inputs, outputs and verification](docs/knowledge/production-parity.md#authored-requests).

Work in the devcontainer (`.devcontainer/`), or in a dedicated virtual machine where `DEDICATED_ENVIRONMENT=1` is set. Then:

| Target | What it does |
|---|---|
| `make install` | installs uv and the locked Python environment, Playwright's Chromium, Firefox and WebKit, PulseAudio, and the pinned Node toolchain of the Baseline check; refuses to run outside CI, a container or a dedicated machine |
| `make expression-study RAVDESS=/path/to/archive` | runs the [matched singing study](docs/knowledge/expression/pilot.md) on separately supplied research audio and prints aggregate results |
| `make word-study RAVDESS=/path/to/archive JAMENDO=/path/to/jamendolyrics` | runs the [word timing audit and local study](docs/knowledge/expression/words.md) on separately supplied research material |
| `make effort-study VOCALSET_TABLES=/path/to/data` | checks [paired VocalSet measurements](docs/knowledge/expression/access.md) using two separately supplied tables |
| `make check` | checks formatting, lint and dependency advisories |
| `make test-fast` | runs `make check` and the repository and tooling tests without rendering |
| `make verify` | the check to run before finishing any change: formatting, lint, vulnerability audits, tests (the page end to end in Chromium, Firefox and WebKit among them), the Baseline 2025 check, separate Python, Rust and JavaScript coverage gates, and the documentation check |
| `make prosody` | builds `build/production-prosody.html`, the unified offline production editor |
| `make audio` | renders a native take in `build/take` with a master, dry tracks and manifest. Choose a fresh directory with `TAKE=path` for another render |
| `make package` | builds the native ZIP, film, lossless audio and unified prosody editor in `dist/` with `SHA256SUMS` |
| `make rust-verify` | checks the complete Row Home mix and its voice, harp and room stages using [preserved parity fixtures](tests/fixtures/parity/README.md), tests edited phrases and [measures native coverage](docs/knowledge/architecture.md) during calibration and testing with a 95% line floor |
| `make production-editor` | builds the shared production engine and an internal prepared-packet Row Home parity fixture |
| `make bundled-editor` | alias for `make prosody` |
| `make verify-editor` | builds and verifies the offline editor against the reference PCM and compiled singers |
| `make production-build` | checks and builds the native and WebAssembly production engine |
| `make javascript-verify` | tests the packaged editor and JavaScript benchmark hosts using the package from `make test` and enforces 95% JavaScript statement coverage |
| `make harp-build` | checks and builds the native and Wasm harp renderer |
| `make test` | packages the ten-second native production and runs the tooling and browser tests |
| `make verify-release` | builds the complete release into `dist/` once, then checks the ZIP, checksums, structure and browser playback |
| `make export` | packages, then draws the whole film in headless Chromium and writes it with the song to `build/bide.mp4` (1920×1080, 24 fps); takes hours without a GPU |
| `make fmt` | formats the Python code |
| `make check-deliverables` | checks the built package's checksums, Baseline compliance and documented file list |
| `make docs-check` | checks the knowledge base, decision records, plan and links |
| `make voice-build` | checks and builds the experimental native and WebAssembly dry vocal renderers |

### Producing a song

See the [operator and song-authoring guide](docs/user/README.md) for authoring outside the checkout, checking a production and interpreting diagnostics. Run this bundled example from the checkout, using the same build directory throughout.

```bash
make native-cli
uv run concert check songs/leaving-of-liverpool/production.json
uv run concert render songs/leaving-of-liverpool/production.json --build build/liverpool
uv run concert remix --build build/liverpool
uv run concert export --build build/liverpool --out build/liverpool.flac
```

`check` validates every cast member and the shared timing. Use `--json` for resolved resources, cast and source-located findings. Add `--resource-path PATH` to `check` or `render` for resources outside the checkout, or set `CONCERT_PATH`. After a render, edit the production's stage positions, backing levels or mix settings and run `remix`. It reuses the recorded tracks, and reports when a score, accent, instrument model, voice or timing change requires a new render. `export` writes lossless FLAC from the existing master.

Score diagnostics print a written `bar:offset` coordinate you can reuse in cues and performance edits. New production inputs declare `"format_version": 1`. See the [coordinate and cue reference](docs/knowledge/description/coordinates.md) for units.

The bundled [Leaving of Liverpool production](songs/leaving-of-liverpool/production.json) casts a Scouse tenor and acoustic guitar at 104 bpm. The [production format](docs/knowledge/description/model.md#production-timeline) describes the file layout. Use `"accent": "scouse"` or `"accent": "irish"` to select one of the full English accent profiles in a production. The default `make audio` production is [Danny Boy](songs/danny-boy/production.json). Use `PRODUCTION=path/to/production.json` to select another. The standalone stage commands remain available for auditions, diagnostics and film work.

[Row Home](songs/row-home/production.json) is a ten-second example with a baritone, a 3/4 metre and a harp interlude. Build it with `make audio PRODUCTION=songs/row-home/production.json`. Its written dynamics drive the voice through the same performance rules as Danny Boy.

Build [Wild Rover](songs/wild-rover/production.json) with `make audio PRODUCTION=songs/wild-rover/production.json`. The arrangement has four verses, each followed by the chorus, for baritone, fiddle, acoustic guitar, bodhrán and whistle. The build writes separate guitar and bodhrán stems. Use `make audio PRODUCTION=songs/wild-rover/ensemble.json` for the spatial tenor and choir arrangement.

Download `prosody-editor_<version>.html` from the release or run `make prosody` to build `build/production-prosody.html`. The editor opens five bundled productions, offers eight vocal selections, and accepts portable JSON documents that include their score. Use the [Liverpool exercise](docs/user/making-lyrics-sing.md) to try a contraction, move an onset or sing two vowels on one note. Preview a bundled singer's edited line or select the full production mix for Row Home. Use **Sung syllables** to join or split a reading, move a shared boundary or restore the original after reopening. Click a syllable in the accented word to adjust stress. Set emphasis for the word or give one syllable its own emphasis. Each local setting shows what Reset would restore. **Hear proposal** plays the pending change before you apply it. Each sung syllable occupies its actual duration on one ruler. Drag an edge to resize it or move the whole syllable into a gap. Hold Shift to bypass beat and bar snapping. Drag the dot above a syllable to change gain. Zoom in for short sounds. Compare **Hear applied** and **Hear proposal**. Use the two vowel handles to shape the movement between sounds. The arrow keys adjust the focused control. Ctrl+Z and Ctrl+Y undo and redo edits. Reset line restores the selected line’s initial timing and dynamics. Name or duplicate a performance and resume saved work in the same browser. Download or copy the whole vocal cast as JSON to move it elsewhere. Downloads include the score, and earlier documents for bundled songs still open. Use [plan and audition](docs/user/README.md#plan-and-audition-a-line) to check the cast and hear an edited line.

The Wild Rover mix places the performers on a semicircle with the singer straight ahead. The chapel room is enabled and the band gain is raised by 3 dB. See [mix settings](docs/knowledge/description/model.md#mix-settings).

Use the [instrument-authoring guide](docs/user/README.md#author-and-audition-a-bowed-string-instrument) to set up a bowed-string profile.

Use `make audio STRICT_PREFLIGHT=1` to reject unresolved vocal shortfalls before recording. The check evaluates the calibrated singer’s actual phrase. It leaves the interpretation unchanged.

Every random choice is seeded, so the same source and `VERSION_TAG` give a byte-identical page.

The [conversational authoring specification](docs/i34-specification.md) describes the planned ReCLI plug-in. The [CLI audit](docs/knowledge/cli-audit.md) records what works today.

Start with [AGENTS.md](AGENTS.md) and [POLICY.md](POLICY.md), then the [knowledge base](docs/knowledge/index.md) and the [plan](PROJECT_PLAN.md). [Singer Identity and Musical Expression](docs/expressive-singing-research.md) records findings and deferred research.

## Credits

Tune: *Londonderry Air*, traditional. Words: Frederic Weatherly, 1913, public domain.
Made by [ChetasLua](https://github.com/ChetasLua) with Claude Opus 5.5 and a crew of subagents. Female voice, accent, lexicon and the work since by [angloc](https://github.com/angloc).

MIT licence; see [LICENSE](LICENSE).
