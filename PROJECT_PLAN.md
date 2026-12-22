# Project plan

## I32d: Plan and audition a score with optional interpretation

Benefit: A score, lyrics, pronunciation resources and cast can yield a musical first performance before the author writes any overrides.

Deliver:
- Complete the listening review of [automatic and directed readings](docs/knowledge/production-parity.md#repertoire-comparison). Record any remaining changes against the word and written position.
- Review the new ruler and sound controls by ear, including a shortened “bound”, early and late glides and the split “ni-a”. Check touch interaction on a physical device. Record where authors cannot reproduce a desired reading for the independent control study.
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

## I32d.16b: Estimate the useful dimensions of articulation

Benefit: Songwriters can direct a performance with the fewest independently useful choices.

Deliver:
- Audit licences, matched occurrences, recording conditions and annotation quality before acquiring or analysing each permitted subset. Separate effort, connected timing and transfer evidence. Record coverage gaps and obtain consent before collecting any missing contrasts.
- Predefine contrast pairs, baselines, sample size, grouped splits, error limits and listening criteria. Measure mean changes, repeat variability and stable directions by SVD of the full matched contrasts. Exclude current slider definitions from study design. Compare rotations, combinations and total ranks. Produce a reproducible report or a documented insufficiency result.

Docs: change docs/knowledge/expression/dimensions.md, change docs/knowledge/open-questions.md

Publishes: none

Acceptance:
- Report eligible singers, songs and contexts, provenance, exclusions, feature scales, singular spectrum, loadings, grouped uncertainty and performance on unseen material. Explain which effects remain confounded. Keep restricted material out of the tree and builds.
- Freeze candidate bases independently of the existing interface. Report sensitivity to scaling, missing cues and corpus coverage. Record an explicit stop decision if rights, coverage or stability fail. Do not infer a slider count from a variance threshold.

Read first: [evidence](docs/knowledge/expression/evidence.md), [protocol](docs/knowledge/expression/dimensions.md), [decision](docs/decisions/0040-expressive-controls.md)

## I32d.16c: Validate expressive choices in complete phrases

Benefit: A listener can identify the intended delivery without losing the words or the beat.

Deliver:
- Compare independent designs for the entire control set against one another, then benchmark the current editor under identical conditions. Report limitations of the synthesiser separately. Allow wholesale replacement and preserve authored readings through versioned import.
- Adopt only supported changes for both hosts. Document any new musical control, its defaults, scope and compatibility. Keep corpus work and listening panels outside routine CI.

Docs: change docs/knowledge/expression/design.md, change docs/knowledge/expression/evidence.md, change docs/user/making-lyrics-sing.md, change docs/user/formats-v1.md

Publishes: none

Acceptance:
- Apply the registered blind phrase tests to “Oh”, both “bound” contexts and unseen words, singers and accents. Report discrimination, direction, naturalness, intelligibility and uncertainty. Compare dry and mixed examples. Measure songwriter target accuracy, editing time and unintended changes. Report the best supported total count and axes, trade-offs and uncertainty. Test alternative bases of the same rank and justify any retained controls.
- For any adopted change check independent operation, score and cue preservation, feasible release, unaffected neighbours, cache invalidation, cross-host parity, reset, undo and portable re-import. Review changed references by ear.

Read first: [shared planner](docs/knowledge/expression/design.md), [listening](docs/knowledge/expression/dimensions.md#listen-before-choosing-controls), [specification](docs/i33-specification.md#choosing-expressive-controls)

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
