# Project plan

## I32f: Complete remix and export and retire the Python application

Benefit: The complete native production workflow runs from authored files on a machine without Python.

I32f.7 replaced the live Python take, plans, check reports and diction examples in verification with [preserved evidence](tests/fixtures/parity/README.md). The offline editor and Rust verification share the same prepared production. Isolate the remaining voice and room DSP comparisons and the historical experiments before removing the Python application. Keep the tagged page encoder and its size limit.

Deliver:
- Preserve the page encoder’s size limit, requantisation and metadata when retiring the Python application.
- Replace the remaining reference consumers before removing their stages. Move shared schema and diction data out of retiring packages, web assets to `web/`, independent tools to `tools/` and shared evidence to `tests/fixtures/`. Keep timing experiments in `benchmarks/`.
- Remove redundant application implementations, parity runners that require them, unused dependencies and stale documentation. Keep small reference fixtures, their provenance and independent build, packaging, capture and CI tooling. Retain Python where useful for those tasks.

Docs: change README.md, change docs/user/README.md, change docs/knowledge/architecture.md, change docs/knowledge/tech-stack.md

Publishes: none

Acceptance:
- Exercise `check`, `plan`, `audition`, `render`, `remix` and `export` on a fresh external production without Python, a virtual environment, a checkout or a precomputed plan. Run the established application and parity tests through the migrated entry points.
- Confirm [native remix](docs/user/formats-v1.md#native-remix) matches a fresh render, balance, seating, room and fade edits preserve stem hashes, missing or altered inputs are rejected, decoded FLAC matches the master and failed exports leave existing files intact. Verify metadata and repeatability.
- Run `make verify` with short fixtures, check the packaged editor offline and retain full release checks on tags. Confirm that build and CI work after removal of the Python application and its dependencies.

Read first: [Rust application runtime](docs/decisions/0034-rust-application-runtime.md), [architecture](docs/knowledge/architecture.md), [verification scope](docs/decisions/0033-verify-with-short-productions.md)

## Deferred

Repeat the [articulation checks](docs/knowledge/production-parity.md#articulation-checks) on a physical touchscreen before and after resuming a named performance. Check second-finger cancellation on a vowel endpoint, separation of neighbours, stability below gain and the sound of Apply and Undo. Record differences from the browser checks. Keep the historical repertoire signatures pending wider listening review.

[Singer Identity and Musical Expression](docs/expressive-singing-research.md) owns the open listening and calibration studies, including the [voice comparisons](docs/knowledge/singer-profile.md#voice-identity). Resume them separately from delivery. I32f export can proceed without research results. Bring an adopted finding into the relevant product increment under [decision 0041](docs/decisions/0041-independent-expression-research.md).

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
- Reuse the [shared measurements](docs/expressive-singing-research.md#independent-work-plan) for pitch, vowel formants, vibrato and source estimates when calibrating an individual profile.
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
Read first: [reader comparison](docs/knowledge/description/score-format.md#native-reader-comparison), [proposed readers](docs/decisions/0036-native-score-readers.md), [decision 0016](docs/decisions/0016-score-format.md)

### I34: Direct performances through a Model Context Protocol server

Benefit: A songwriter can use a compatible assistant to inspect a performance, compare interpretations and save the preferred edits for further work in Concert.

Deliver:
- Expose score, cast, pronunciation, stress, timing and effective settings through a thin MCP adapter to the shared engine. Keep natural-language interpretation in the client.
- Support scoped edits, audition and comparison, undo, restore, save, render and export. Return explicit changes, affected locations and diagnostics. Use the same performance documents as the CLI and editor.

Docs: change README.md, change docs/user/README.md, change docs/knowledge/architecture.md, change docs/knowledge/tech-stack.md

Publishes: none

Acceptance:
- Use a client to inspect one word, preview an alternative, compare it with the original and save the selection. Open the result in the editor and native CLI, verify matching plans, then restore the original.
- Confirm invalid edits leave the source intact. Reproduce the same result without an assistant from the saved inputs and seed. Keep client-specific logic outside the synthesis engine.

Read first: [shared application engine](docs/knowledge/architecture.md#shared-application-engine), [sung words](docs/knowledge/performance/sung-words.md), [performance defaults](docs/decisions/0035-performance-defaults.md)
