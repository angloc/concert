# Project plan

## I26: Standardise score coordinates and units

Benefit: an author can copy a score position from a diagnostic into a cue or performance edit without converting units.

Deliver:
- Use `bar:offset` for written positions, with the written bar label and an exact, zero-based offset in quarter-note units. Define pickup labels, bar suffixes and disambiguation for repeated labels.
- Give musical cues a written position or a named section plus an offset in quarter-note units. Preserve sung-word cues and elapsed-time cues with their existing meanings.
- Make timing and pitch adjustment units explicit. Version the affected production input formats and migrate the bundled files. Read unversioned files with their original semantics.

Docs: change README.md, change docs/knowledge/description/model.md

Publishes: none

Acceptance:
- A coordinate from a diagnostic resolves to the same written position when used in a cue or performance edit. Cover pickups, fractional offsets, alternate endings, ambiguous labels and a cue inside an instrumental section.
- With the same toolchain, fitted shapes and seeds, all four bundled songs and the Wild Rover ensemble retain identical cue times, vocal plans, dry stems and mix audio. Compare the packaged release artifacts as well.

Read first: [description model](docs/knowledge/description/model.md), [score format evidence](docs/knowledge/description/score-format.md), [metric clock](docs/decisions/0018-metric-clock.md)

## I27: Validate new songs and document the authoring workflow

Benefit: a fresh agent can author, check and render a short new song from a musical brief.

Deliver:
- Publish versioned references for the authored formats, with machine-readable schemas for JSON and notation guidance for ABC and the lexicon.
- Extend `concert check` with cross-file checks, a report of resolved resources and cast, and stable JSON diagnostics alongside the terminal output. Identify the source file and field or score position of each finding.
- Write an operator skill and a song-authoring skill around tested examples. Keep procedure and field definitions in the operator documentation and format reference.

Docs: change README.md, add docs/user/README.md, add skills/operate/SKILL.md, add skills/author-song/SKILL.md

Publishes: none

Acceptance:
- A fresh agent given the brief, skills and CLI authors a song outside the checkout, repairs a broken reference from the diagnostic, explains the remaining advisories, and produces a listening take and FLAC.
- Checks identify a misspelt setting and a reference to a missing sung word before synthesis.

Read first: [description model](docs/knowledge/description/model.md), [score format evidence](docs/knowledge/description/score-format.md), [named production resources](docs/decisions/0030-named-production-resources.md)

## I28: Expose production planning and short auditions

Benefit: a director can hear a revised line and inspect its feasibility without rendering the whole song again.

Deliver:
- Expose whole-cast plan-only checks and short auditions through the production CLI. Write the resolved timeline and per-performer findings using the same planner as a full render.
- Connect a prosody editor export to an audition. Reuse fitted shapes and unaffected tracks when their inputs still match.
- Make the resolved plan inspectable and reusable by the Python renderer. Keep file lookup, playback and worker management outside the audio calculations. Record stage timings for representative renders.

Docs: change README.md, change docs/user/README.md, change skills/operate/SKILL.md, change docs/knowledge/architecture.md

Publishes: change the offline prosody editor

Acceptance:
- Change a syllable in the editor, check the resulting plan and hear the revised line. An unchanged track retains its audio when reused.
- Record time from edit to first listen and stage timings for a full render, with the hardware, workload and cache state recorded.

Read first: [description model](docs/knowledge/description/model.md), [vocal feasibility](docs/knowledge/performance/feasibility.md), [architecture](docs/knowledge/architecture.md)

## I29: Author a parametric bowed-string instrument

Benefit: an author can create and evaluate a new instrument profile within an existing synthesis family.

Deliver:
- Document and validate the bowed-string parameters, units and capabilities. Use fiddle, viola and cello as references when authoring a double bass profile.
- Provide a common-passage audition and a range and articulation probe at a shared playback gain. Write an instrument-authoring skill around those checks.

Docs: change README.md, change docs/user/README.md, add skills/author-instrument/SKILL.md

Publishes: none

Acceptance:
- The double bass profile validates, renders and can be compared with the reference instruments in both auditions.
- Audition evidence records which behaviours the parameters reproduce and which require changes to the shared model.

Read first: [instrumental performance](docs/knowledge/description/model.md#instrumental-performance), [architecture](docs/knowledge/architecture.md)

## I30: Test a shared native and browser audio renderer

Benefit: measured native and browser results establish whether one audio implementation can serve both deployments.

Deliver:
- Port the room processor to Rust as the first test. Run the same implementation in a native executable and as WebAssembly in a browser worker. Feed both builds the same prepared stems and mix settings as the Python reference.
- Record audio differences, elapsed time and peak memory on the same machine. Use the results to decide which interfaces to stabilise and which render stages to port next.

Docs: change docs/knowledge/architecture.md, change docs/knowledge/tech-stack.md

Publishes: none

Acceptance:
- Render the room stage natively and in the browser while the browser interface remains responsive. Compare both outputs against the Python reference using a documented audio-parity criterion.
- Record results for a short production and a voice-heavy excerpt, then use the measurements to select the next bounded port.

Read first: [mix settings](docs/knowledge/description/model.md#mix-settings), [architecture](docs/knowledge/architecture.md)

## I31: Render a complete production natively and in the browser

Benefit: the same production can render on a server or locally in a browser through one audio engine.

Deliver:
- Port the remaining stages needed for one reference production in measured slices, in the order justified by the timings. Keep the resolved-plan interface shared across targets.
- Connect the native and browser hosts to the shared engine and supply the planning operations needed for local excerpt auditions.

Docs: change README.md, change docs/user/README.md, change docs/knowledge/architecture.md, change docs/knowledge/platforms.md

Publishes: change the offline prosody editor

Acceptance:
- Both hosts render the same reference production and a revised excerpt within the agreed audio-parity criteria.
- Compare time to first listen, full-render time and peak memory with the Python baseline for both deployments.

Read first: [description model](docs/knowledge/description/model.md), [architecture](docs/knowledge/architecture.md), [platforms](docs/knowledge/platforms.md)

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
