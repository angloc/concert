# Project plan

## I31: Render a complete production natively and in the browser

Benefit: the same production can render on a server or locally in a browser through one audio engine.

Deliver:
- Port single-line edits, affected-phrase planning and vocal control-frame preparation to shared Rust code. Use the saved Python plan and edited Danny Boy phrase as parity references.
- Port the remaining stages needed for one reference production in measured slices, in the order justified by the timings. Keep the resolved-plan interface shared across targets.
- Connect the native and browser hosts to the shared engine and bundle the data needed to edit and audition the reference production offline.

Docs: change README.md, change docs/user/README.md, change docs/knowledge/architecture.md, change docs/knowledge/platforms.md, add docs/knowledge/production-parity.md

Publishes: change the offline prosody editor

Acceptance:
- Both hosts render the same reference production and a revised excerpt within the agreed audio-parity criteria.
- The offline editor replans and plays a syllable edit with networking disabled. The native reference workflow runs without a Python installation.
- Compare time to first listen, full-render time and peak memory with the Python baseline for both deployments.
- Verify 95% coverage separately for Python, Rust and JavaScript under their language profiles.

Read first: [Rust application runtime](docs/decisions/0034-rust-application-runtime.md), [dry vocal synthesis parity](docs/knowledge/vocal-parity.md), [room renderer results](docs/knowledge/room-parity.md), [description model](docs/knowledge/description/model.md), [architecture](docs/knowledge/architecture.md), [platforms](docs/knowledge/platforms.md)

## I32: Complete the native application migration

Benefit: the native Concert production workflow runs without a Python installation.

Deliver:
- Port the remaining user-facing production operations to Rust and route the native `concert` commands through the shared engine.
- Keep build preparation, packaging, CI checks and parity reference runs available through Python tooling.

Docs: change README.md, change docs/user/README.md, change docs/knowledge/architecture.md, change docs/knowledge/tech-stack.md

Publishes: none

Acceptance:
- The documented native production workflow runs in an environment without Python, including checking, planning, auditioning, rendering, remixing and exporting.
- Run the established application tests and parity fixtures against the migrated entry points. The build and CI retain their verification paths.

Read first: [Rust application runtime](docs/decisions/0034-rust-application-runtime.md), [architecture](docs/knowledge/architecture.md), [dry vocal synthesis parity](docs/knowledge/vocal-parity.md)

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
