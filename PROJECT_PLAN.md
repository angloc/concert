# Project plan

## I32d: Plan and audition a score with optional interpretation

Benefit: A score, lyrics, pronunciation resources and cast can yield a musical first performance before the author writes any overrides.

Deliver:
- Complete the listening review of [automatic and directed readings](docs/knowledge/production-parity.md#repertoire-comparison). Record any remaining changes against the word and written position.
- Review the complete repertoire signatures against the accepted readings before replacing the historical reference. Keep routine CI on short examples.

Docs: change docs/user/README.md, change docs/user/formats-v1.md, change docs/user/making-lyrics-sing.md, change docs/knowledge/description/model.md, change docs/knowledge/architecture.md, change docs/knowledge/performance/sung-words.md

Publishes: none

Acceptance:
- In both Liverpool occurrences, distinguish standalone “for” from stressed “for-” in “California”. Compare the earlier and revised readings by ear. Check the contraction and sustained “bound”, the timing of “once more” and both vowels on the final note of “California”. Verify the intended vowel count, stress, timing, musical continuity and native/worker agreement. Test another singer, accent and word. Review intentional audio changes before updating reference signatures.
- Check that quiet stress, a long light syllable, changes in sentence emphasis and earlier or later diphthong transitions preserve the score. Test old documents, reset and re-import across hosts.
- Compare an omitted performance, a version-only document and the equivalent explicit defaults on a short production with a cast and no named section dependencies. Verify identical plans and auditions. Test an isolated change at each level, an explicit zero or unity value, reset and export followed by re-import. Preserve existing explicit performances, including the ten-second Row Home clock and its interlude cue.
- Audition the bundled repertoire without expressive overrides, retaining structural references where needed. Review phrasing, intelligibility, balance and musicality by ear. Use short representative fixtures in routine CI.
- Exercise cold planning, fitted voice reuse, saved plans, an edited line, stale inputs and protection of completed builds. Compare native and offline auditions, timings and diagnostics. Verify that unaffected phrases keep their original results.

Read first: [sung words](docs/knowledge/performance/sung-words.md), [performance rules](docs/decisions/0019-performance-rules.md), [interpretation defaults](docs/decisions/0035-performance-defaults.md), [metric clock](docs/decisions/0018-metric-clock.md), [vocal parity](docs/knowledge/vocal-parity.md)

## I32d.13: Map written lyrics to sung syllables

Benefit: The songwriter can hear a contraction or a split without changing the score, and recover the original performance exactly.

Deliver:
- Introduce the shared assignment model, stable occurrence and sung identities, note spans, reversible source information and a versioned portable performance document.
- Preview Join, Split, Restore original and a shared boundary move. Show original and proposed spellings, readings, counts, pitch assignments and affected choices. Suggest a reading and initial division. Accept an explicit alternative where feasible.
- Check alignment, feasibility, permissions, timing and cue references before applying one transaction. Migrate existing prosody documents and preserve inherited choices.

Docs: change docs/user/formats-v1.md, change docs/user/making-lyrics-sing.md, change docs/knowledge/performance/performance-map.md, change docs/knowledge/description/coordinates.md

Publishes: none

Acceptance:
- Join “I am” across two pitches and split a single-note “fire”. Compare native and worker assignments, cue targets, diagnostics and auditions. Preserve all written text, ties, pitch changes, later occurrences and unaffected phrases.
- Reopen a joined performance without history, restore the source and compare both original overrides and sound. Test a second edit on a mapped span. Reject stale references, crossings, impossible timings and unresolved conflicts without damaging the last playable document.
- Import versions 1–3, including accented readings and explicit neutral values. Compare migrated playback and round-trip the new document.

Read first: [assignment decision](docs/decisions/0039-sung-assignments.md), [mapping and identity](docs/knowledge/performance/performance-map.md#mapping-and-identity), [songwriter operations](docs/i33-specification.md#written-and-sung-syllables)

## I32d.14: Show the effective reading and inherited settings

Benefit: The songwriter can see what the singer will do, what the author changed and exactly what Reset will restore.

Deliver:
- Show each effective value, origin and applicability. Calculate the reset result from the current draft. Make the dropdown the single syllable stress control and render the accented word with clickable syllables, bold selection and underlined local stress choices.
- Keep the accent picker for free text. Support word emphasis and local exceptions independently of stress and written accent.

Docs: change docs/user/making-lyrics-sing.md, change docs/user/README.md, change docs/knowledge/performance/sung-words.md

Publishes: none

Acceptance:
- Move the primary in “California”, suppress it, explicitly match the inherited value and reset. Check selection, provenance and accessible descriptions. Reopen and verify identical authored intent after a change of pronunciation defaults.
- Change one draft setting while another is overridden. Verify the displayed reset prediction matches the actual result. Retain quiet stress, unrelated choices and deliberate zero values. Report conflicting marks.

Read first: [stress and emphasis](docs/i33-specification.md#stress-and-emphasis), [shared controls](docs/knowledge/performance/performance-map.md#shared-controls)

## I32d.15: Edit onset, release and dynamics on the ruler

Benefit: The songwriter can shorten a syllable, leave silence or move it as a unit while seeing its written position.

Deliver:
- Edit phrase tempo, phrasing and overall dynamics on the same clock as syllable and articulation detail. Retain written boundaries. Add lozenge edge, body and shared boundary drags, the continuous dynamics rod, equivalent numeric readouts and accessible keyboard controls.
- Open the contextual panel on selection. Keep hover stable. Show consonant budgets, rests, gaps and breaths. Reuse the mapping operations and independent resets.

Docs: change docs/user/README.md, change docs/user/making-lyrics-sing.md, change docs/knowledge/architecture.md, change docs/knowledge/performance/performance-map.md

Publishes: none

Acceptance:
- Exercise pointer, touch and keyboard selection, snapping and bypass on narrow and wide screens. Compare numerical and graphical edits on the same clock, including a tempo change. Verify one drag makes one undo step and a phrase edit retains local exceptions.
- Shorten “bound” without clipping the closing consonants or moving “once more”. Check a deliberate silence, a breath, a multi-note syllable and an infeasible release. Confirm gain applies once and preserves musical dynamics.

Read first: [ruler](docs/i33-specification.md#timing-and-dynamics-on-the-ruler), [consonant timing](docs/knowledge/performance/consonant-timing.md), [performance map](docs/knowledge/performance/performance-map.md)

## I32d.16: Shape vowel movement within the syllable

Benefit: The songwriter can hear and control both the timing and smoothness of a vowel change without having to classify it.

Deliver:
- Replace the separate connection, vowel change and paired-vowel inputs with two accent-aware sound menus and a draggable transition interval. Offer examples, suggested alternatives, the supported inventory and audition at pitch.
- Resolve natural glides, single vowels and two targets within the available vowel time. Display milliseconds and percentages. Keep separation automatic and evaluate whether a separate attack control is useful.

Docs: change docs/user/making-lyrics-sing.md, change docs/user/formats-v1.md, change docs/knowledge/performance/sung-words.md, change docs/knowledge/performance/performance-map.md

Publishes: none

Acceptance:
- Compare the glide, paired vowels and split “ni-a” in Liverpool. Only the split adds a sung syllable. Check early and late “bound”, a different accent and a single vowel with no second target.
- Check the 600 ms example, both handles, moving a fixed-width band, a shortened vowel, physical limits, reset and re-import. Compare native and offline timing and sound. Review intelligibility and continuity by ear.

Read first: [vowel controls](docs/i33-specification.md#shaping-the-vowel), [shared controls](docs/knowledge/performance/performance-map.md#shared-controls), [feasibility](docs/knowledge/performance/feasibility.md)

## I32d.17: Recover and duplicate complete performances

Benefit: The songwriter can work on several interpretations of one score, resume each at the last selection and transfer the whole cast in one document.

Deliver:
- Add named performances, duplication, independent undo and redo across performers, last selection and automatic browser-local recovery. Keep portable export independent of browser storage.
- Integrate the complete editing workflow. Reuse short native and offline comparisons in routine CI and run the full [repertoire comparison](docs/knowledge/production-parity.md#repertoire-comparison) for listening review.

Docs: change docs/user/README.md, change docs/user/formats-v1.md, change docs/knowledge/architecture.md, change docs/knowledge/performance/performance-map.md

Publishes: none

Acceptance:
- Switch songs and singers, close and reopen, then undo and redo a join, split and drag with buttons and shortcuts. Keep text undo local. Confirm a new edit clears only its own redo path. Verify duplication isolates subsequent changes.
- Round-trip all ensemble roles in a fresh browser without local state. Test unavailable or full storage, interrupted saves, incompatible data and an identity collision. Keep the last valid work exportable and explain recovery limits.
- Compare the complete directed and automatic repertoire and check unchanged audio where no new choice is made. Record listening judgements before revising references.

Read first: [saving and recovery](docs/i33-specification.md#saving-and-recovery), [portable edits](docs/knowledge/performance/performance-map.md#portable-edits-and-local-recovery)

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
