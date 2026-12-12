# Project plan

## I32a: Give Rust and Python equal standing in the repository

Benefit: Developers can build and check the Rust application from the repository root without changing the audio or the files users receive.

Deliver:
- Move the virtual Cargo workspace, single lockfile and pinned toolchain from `benchmarks/` to the root beside `pyproject.toml` and `uv.lock`. Keep the resolver, versions and Python imports unchanged.
- Move voice, fit, harp, room, production and editor-engine intact to `crates/`, together with their tests, model data and the shared stereo helpers. Keep package names, worker interfaces and the path-remapping wrapper stable.
- Update Make, devcontainer setup, linting, coverage, browser hosts and fixtures. Discover Rust packages and targets from locked Cargo metadata. Keep separate Wasm builds where enabling several worker features would combine their exports. Add Cargo to the weekly Dependabot group.
- Preserve the distinction between intermediates in `build/`, short verification packages and release files in `dist/`. Leave the Python source tree in place while its application modules still have callers.

Docs: change README.md, change docs/knowledge/architecture.md, change docs/knowledge/tech-stack.md, change docs/knowledge/room-parity.md, change docs/knowledge/vocal-parity.md, change docs/i33-specification.md

Publishes: none

Acceptance:
- Compare package identities, dependency versions, native test discovery and Wasm exports before and after the move. Run `make verify` with the existing independent 95% coverage floors and no skipped tests.
- Build twice from clean directories at the same tag. Compare the compiler, Wasm and unified editor byte for byte between the two builds. Check the packaged page offline against all 162 preview signatures and both Row Home mixes.

Read first: [architecture](docs/knowledge/architecture.md), [Rust application runtime](docs/decisions/0034-rust-application-runtime.md), [editor evidence](docs/i33-specification.md)

## I32b: Share the application engine between native and browser hosts

Benefit: The same edit produces the same musical decisions and audio on either host.

Deliver:
- Extract the reusable logic in editor-engine into a host-independent Rust engine. Give the native command responsibility for files, arguments, diagnostics and exit status. Give the Wasm adapter responsibility for exports and memory transfer. Keep interaction, browser files and playback in JavaScript.
- Share typed inputs for phrase resolution, voice fitting, synthesis and mixing. Keep existing packet formats at the compatibility boundary. Separate the application command from the parity runners and disambiguate the Python and Rust executables during migration.
- Establish the handover for every remaining operation. Capture small reference inputs, expected results, tolerances and provenance, compare Rust with Python, switch callers and retire the superseded Python code and tests once the replacement covers their behaviour.

Docs: change README.md, change docs/knowledge/architecture.md, change docs/knowledge/production-parity.md

Publishes: none

Acceptance:
- Send the same authored phrase and syllable edit through the native host and the packaged offline worker. Compare resolved events, frame counts and stereo samples using the established parity checks. Reproduce both Row Home mixes and exercise singer selection, reset and replay with networking disabled.
- Record cold start, first listen, warm replay and edited render separately on the same machine. Demonstrate that a changed phrase can reuse the unaffected plan.

Read first: [shared engine](docs/knowledge/architecture.md#shared-application-engine), [production parity](docs/knowledge/production-parity.md), [dry vocal synthesis parity](docs/knowledge/vocal-parity.md)

## I32c: Read authored productions and implement native check

Benefit: Authors can validate an external song and its cast without installing Python or preparing a score in advance.

Deliver:
- Compare parser support for equivalent ABC, partwise MusicXML and compressed MXL inputs before choosing dependencies. Replace the runtime paths through abc2xml and music21. Retain exact written positions until a rendering clock is needed.
- Resolve explicit paths at their declaring files and named resources in CLI, environment and bundled order. Validate documents, cast, parts, ranges, tempo, lexicon, cues and section references with source locations.
- Define the compatible input contract for an optional performance file, including a version-only document (`{"format_version": 1}`), sparse overrides and existing explicit performances. Provide the same structural information to `check`, planning and the editor catalogue.

Docs: change docs/user/README.md, change docs/user/formats-v1.md, change docs/knowledge/description/coordinates.md, change docs/knowledge/description/model.md, change docs/knowledge/tech-stack.md

Publishes: none

Acceptance:
- Compare parts, pitches, exact onsets and durations, lyrics, harmony, dynamics and marks across equivalent scores. Include pickups, ties, rests, repeated bar labels and multiple parts. Diagnose unsupported or malformed notation without silent loss.
- Run `concert check` outside the checkout without Python. Compare human and JSON reports, pointers, warnings and exit status for valid and invalid resources. Distinguish an omitted interpretation from a missing explicitly named file or an invalid override.

Read first: [score format evidence](docs/knowledge/description/score-format.md), [coordinates](docs/knowledge/description/coordinates.md), [resource lookup](docs/decisions/0030-named-production-resources.md), [interpretation defaults](docs/decisions/0035-performance-defaults.md)

## I32d: Plan and audition a score with optional interpretation

Benefit: A score, lyrics, pronunciation resources and cast can yield a musical first performance before the author writes any overrides.

Deliver:
- Derive phrase boundaries, rests and the full metric span from notation, including instrumental openings, interludes and endings. Preserve explicit boundaries, section labels, verse selectors and named cues. Share the lead clock across the cast.
- Apply the [precedence rules](docs/decisions/0035-performance-defaults.md) in one resolver. Supply neutral mood, singer colour and vibrato, expressive timing, dynamics, articulation, seating and reproducible player variation. Retain existing explicit timing, diction, permissions, feasibility checks and strict failures.
- Route `plan`, `audition` and editor catalogue generation through the engine. Move cast and section selection out of Python packaging. Show effective values in the editor, save only authored differences and let reset restore inherited values. Preserve portable edit documents and their score information.

Docs: change docs/user/README.md, change docs/user/formats-v1.md, change docs/knowledge/description/model.md, change docs/knowledge/architecture.md

Publishes: none

Acceptance:
- Compare an omitted performance, a version-only document and the equivalent explicit defaults on a short production with a cast and no named section dependencies. Verify identical plans and auditions. Test an isolated change at each level, an explicit zero or unity value, reset and export followed by re-import. Preserve existing explicit performances, including the ten-second Row Home clock and its interlude cue.
- Audition the bundled repertoire without expressive overrides, retaining structural references where needed. Review phrasing, intelligibility, balance and musicality by ear. Use short representative fixtures in routine CI.
- Exercise cold planning, fitted voice reuse, saved plans, an edited line, stale inputs and protection of completed builds. Compare native and offline auditions, timings and diagnostics. Verify that unaffected phrases keep their original results.

Read first: [performance rules](docs/decisions/0019-performance-rules.md), [interpretation defaults](docs/decisions/0035-performance-defaults.md), [metric clock](docs/decisions/0018-metric-clock.md), [vocal parity](docs/knowledge/vocal-parity.md)

## I32e: Render productions with reusable instrument models

Benefit: An author can add an instrument within an existing physical model by supplying its profile alone.

Deliver:
- Render Row Home from authored inputs first. Generalise arrangement, ensemble sections, transposition, deterministic variation, stem placement, room processing, stereo mastering and build manifests for `concert render`.
- Share excitation, string propagation, damping and body response in the Rust instruments library. Start with the lever harp and steel-string acoustic guitar. Read physical characteristics and excitation defaults from profiles. Apply playing technique, strum direction, timing and damping from notation and performance.
- Port bowed strings, bodhrán, whistle, pipes and remaining effects by family. Move instrument-specific resonances, filtering and register values into data. Reuse plucking for pizzicato while retaining the bowed instrument's body.

Docs: change docs/user/README.md, change docs/user/formats-v1.md, change docs/knowledge/description/model.md, change docs/knowledge/architecture.md, change docs/knowledge/production-parity.md

Publishes: none

Acceptance:
- Compare seeded harp and steel-string passages with the original stems and across both Rust hosts. Cover attack, release, damping, body response and sympathetic resonance where applicable. Check arco and pizzicato through the same body.
- Add a nylon-string guitar through a model JSON file alone. Select it by resource name for the same written part without changing the engine, registry or schema. Verify distinct, repeatable sound, exact restoration on switching back and a field-specific error for an invalid profile. Apply this data-only test to each further family where the physics already exists.
- Render a short ensemble from source without Python. Compare stems, cues, channel lengths, master, reports and manifest against the existing fixtures. Exercise room on and off, positioning and a repeat render with the same seed. Confirm that an omitted performance and the version-only document also yield identical audio, including a bowed part without an explicit seat.

Read first: [instrument model](docs/knowledge/description/model.md#instrumental-performance), [shared engine](docs/knowledge/architecture.md#shared-application-engine), [production parity](docs/knowledge/production-parity.md), [room parity](docs/knowledge/room-parity.md)

## I32f: Complete remix and export and retire the Python application

Benefit: The complete native production workflow runs from authored files on a machine without Python.

Deliver:
- Route `remix` through Rust manifest and fingerprint checks, stem reuse, stage placement and mixing. Implement lossless FLAC export with safe replacement. Preserve the separate page encoder requirements before removing shared encoding code.
- Audit stage commands, Make recipes, scripts and editor assembly. Switch or retire each remaining application caller. Move shared schema and diction data out of retiring packages, web assets to `web/`, independent tools to `tools/` and shared evidence to `tests/fixtures/`. Keep timing experiments in `benchmarks/`.
- Remove redundant application implementations, parity runners that require them, unused dependencies and stale documentation. Keep small reference fixtures, their provenance and independent build, packaging, capture and CI tooling. Retain Python where useful for those tasks.

Docs: change README.md, change docs/user/README.md, change docs/knowledge/architecture.md, change docs/knowledge/tech-stack.md

Publishes: none

Acceptance:
- Exercise `check`, `plan`, `audition`, `render`, `remix` and `export` on a fresh external production without Python, a virtual environment, a checkout or a precomputed plan. Run the established application and parity tests through the migrated entry points.
- Confirm that mix edits preserve stem hashes, missing or altered inputs are rejected, decoded FLAC matches the master and failed exports leave existing files intact. Verify metadata and repeatability.
- Run `make verify` with short fixtures, check the packaged editor offline and retain full release checks on tags. Confirm that build and CI work after removal of the Python application and its dependencies.

Read first: [Rust application runtime](docs/decisions/0034-rust-application-runtime.md), [architecture](docs/knowledge/architecture.md), [verification scope](docs/decisions/0033-verify-with-short-productions.md)

## Deferred

### I20: Video production
Benefit: a film can use a production's shared musical cues or its own elapsed timing.
Deliver:
- A video script for shots, cast, action and transitions, designed against a second visual work. Support a video-only production on elapsed time.
- Playback and export for the selected production, with renderer, authoring tools and release media chosen for the work.
Docs: change README.md
Publishes: none
Acceptance:
- A second visual work demonstrates the video script and its timing through playback and export.
- Musical cues and fixed elapsed-time cues resolve as specified by the production timeline.
Read first: [description model](docs/knowledge/description/model.md), [film](docs/knowledge/film/index.md), [decision 0024](docs/decisions/0024-production-timeline.md)

### I18: Singer profiles measured from recordings
Benefit: a singer profile, and the voice model behind it, can be checked against real singing and calibrated from it.
Deliver:
- A measurement pipeline over recordings, using established analysis tools: pitch, formants per vowel, vibrato and source estimates.
- Profiles measured from recordings.
- A comparison that measures a render and a recording on the same quantities.
Docs: none
Publishes: none
Acceptance:
- For one consenting singer: a profile measured from recordings, a render from that profile, and a report of the measured differences between the render and the recordings.
- The singer's written consent and the rights to the recordings are recorded.
Read first: [singer profile](docs/knowledge/singer-profile.md), [voice model](docs/knowledge/voice-model.md), [decision 0020](docs/decisions/0020-measurable-singer-profiles.md), [open questions](docs/knowledge/open-questions.md)

### I19: Notation breadth across genres
Benefit: songs in other genres can be written and read without loss.
Deliver:
- Round trips like the score format evidence for drum kit and other unpitched percussion, guitar tablature, microtonal pitch, swing feel and chart-only music.
- A fix or a decision record for each loss.
Docs: none
Publishes: none
Acceptance:
- For each case, a fixture reads into the score model and back to MusicXML, and the losses are listed.
- Each loss is fixed or recorded in a decision.
Read first: [score format evidence](docs/knowledge/description/score-format.md), [decision 0016](docs/decisions/0016-score-format.md)
