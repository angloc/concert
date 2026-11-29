# Project plan

## I4: Test coverage of the Python code
Benefit: a regression in the voice, band, mix or page assembly is caught by a test before anyone has to listen for it.
Deliver:
- Explicit band and mix inputs in place of import-time score and build reads.
- Tests through ordinary module interfaces on short fixtures in isolated output directories. Add excerpt rendering if the fixtures need it.
- Apply the coverage floor to all Python and supersede the remaining exemption in decision 0015.
Docs: none
Publishes: none
Acceptance:
- Individual tests fit the 60-second limit and run independently of other build directories.
- Statement coverage of all Python is at least 95%.
- `make verify` passes.
Read first: [architecture](docs/knowledge/architecture.md), [decision 0015](docs/decisions/0015-transitional-compliance.md)

## I5: Model corrections settled
Benefit: the female Danny Boy stays intelligible through the ghost verse at normal speed.
Deliver:
- Isolate the cause of the later-verse intelligibility loss (`burstgain` first): ghost lines with the five corrections on and off, and against the `dboh` build.
- Check `relcoda`, `fricrel`, `siblip` and `diphhold` on the female singer at 1.0×, through the ageing and ghost personas; make each a default or remove it.
- Remove switches not adopted.
- Include the current per-singer vowel fit in the normal-speed comparison. Record each verdict with its source revision, singer, persona, line, options and an excerpt or reproducible render command. Reserve examples for I6 validation.
Docs: none
Publishes: change `bide_<version>.html`
Acceptance:
- The owner judges every verse of the full build intelligible at 1.0×.
- Every remaining correction is on by default; unadopted switches are gone.
Read first: [model corrections](docs/knowledge/performance/model-corrections.md), [listening verdicts](docs/knowledge/performance/listening-verdicts.md), [open questions](docs/knowledge/open-questions.md)

## I11: Score reading
Benefit: a song or arrangement written as ordinary notation, in ABC or MusicXML, is read into one score model with nothing lost.
Deliver:
- A `score` module under `src/` that reads ABC through abc2xml, and MusicXML through music21, into one score model in metric time: parts, notes, ties, words and their syllables, dynamics, hairpins, articulations, breath marks, fermatas, harmonics, tempo, key, metre and chord symbols.
- The project's own chord-symbol parser, which turns chord text into a root, a bass and a set of pitch classes. Preserve the written symbol and its score position through the converter and the MusicXML round trip.
- MusicXML export of a score model.
- The Danny Boy melody, words, chords and harp part in ABC as a test fixture.
Docs: none
Publishes: none
Acceptance:
- The Danny Boy fixture reads back with every note's pitch, onset and duration, every syllable on its note, and every dynamic, hairpin, breath mark, fermata, harmonic and chord symbol, both from ABC and after a round trip through MusicXML.
- Tests through ABC import and MusicXML round trip verify the location, written symbol and musical meaning for `add9`, `6/9`, `7b9`, `#11`, `sus2`, `sus4`, `7sus4` and slash chords.
- music21's ABC reader is not called anywhere.
- The pull request records the licence, packaging and maintenance state of abc2xml, and the alternatives considered, partitura among them.
- `make verify` passes.
Read first: [description model](docs/knowledge/description/model.md), [score format evidence](docs/knowledge/description/score-format.md), [decision 0016](docs/decisions/0016-score-format.md), [decision 0017](docs/decisions/0017-chord-symbols.md)

## I12: Score check
Benefit: a mistake in a written score, such as a bar of the wrong length or an accidental that carries too far, is reported before anything is rendered.
Deliver:
- A check over the score model, run before rendering: bar lengths against the metre; notes outside the key and outside the sounding chord, flagged; syllables per word against the lexicon; each part against the chord line.
- Give each diagnostic a location and severity. Warn by default. Strict mode fails on structural errors and on other diagnostics designated as failures. Plausible passing notes and tensions can be advisories.
Docs: none
Publishes: none
Acceptance:
- Fixtures exercise a short bar, mismatched syllables, an accidental problem and a deliberate passing note or suspension. Verify the interpreted pitches across the barline for the accidental case. Reports name the place and severity. Strict mode fails on structural errors and can pass with musical advisories.
- The Danny Boy fixture passes, or its warnings are accepted by the owner.
- `make verify` passes.
Read first: [description model](docs/knowledge/description/model.md), [score format evidence](docs/knowledge/description/score-format.md), [decision 0004](docs/decisions/0004-shortfall-default.md)

## I13: Shared production timeline
Benefit: tempo and rubato can change while musical events and their cues stay in sync.
Deliver:
- One performance-derived map from metric positions to elapsed time. Route musical timing for the voice, band and mix through it. Replace the band's separate clock and put the intro, interlude and outro on the musical timeline.
- One resolved production timeline with a common time origin, duration and named cues. Beat cues resolve through the tempo map. Word cues resolve to the performed onset or end of an identified occurrence. A cue specified in elapsed time keeps that time.
- Feed resolved timing to the existing Danny Boy film adapter.
Docs: none
Publishes: none
Acceptance:
- Musical timings in the score, performance, band and mix go through the tempo map.
- A change to tempo moves a beat cue and its audio events together. A separate change to vocal entry moves the sung-word cue. A fixed elapsed-time cue holds its time, and repeated words resolve to the selected occurrences.
- Pin the reference revision, build environment and version for I13–I15. At the original settings, compare resolved event and cue times, audio and the film adapter's timing against the reference. Check the existing page if its timing adapter or packaging changes.
- Rebuilds are deterministic. Compare whole-artifact bytes where the representation is preserved. For an intentional representation change, verify resolved outputs and document any audible differences.
- `make verify` passes.
Read first: [description model](docs/knowledge/description/model.md), [architecture](docs/knowledge/architecture.md), [decision 0018](docs/decisions/0018-metric-clock.md), [decision 0024](docs/decisions/0024-production-timeline.md)

## I14: Danny Boy as an audio production
Benefit: Danny Boy builds from a production definition that another song can also use.
Deliver:
- A production definition in `songs/danny-boy/` selects the score, lexicon, casting and performance through its audio script. The audio build writes a mix and resolved timeline independently of the browser and film scenes. The existing illustrated page uses the resulting audio and timing.
- `songs/danny-boy/` holds the song as a score (melody, words and chord line) and a performance file: casting, personas over spans, the tempo map's data, and the current interpretation tables (`FEEL`, `LATE`, `CUT`, `VIB`, `ARC`, `COL`) as overrides anchored to score positions.
- Words take their phones from the lexicon and accent only; the phones and the `CH` table leave the score code.
- The Danny Boy tables, personas, line-specific code and paths removed from the music, voice and mix code.
Docs: change README.md
Publishes: none
Acceptance:
- The ordinary audio build selects Danny Boy through its production definition. Score, diction, interpretation, casting and timing come from the declared inputs. I15 completes the arrangement migration.
- Compare with the pinned reference from I13. List the pronunciation differences and obtain the owner’s listening acceptance. The existing illustrated page still builds.
- The owner has settled the written-rubato and chord-table questions, and both are removed from open questions.
- `make verify` passes.
Read first: [description model](docs/knowledge/description/model.md), [open questions](docs/knowledge/open-questions.md), [decision 0019](docs/decisions/0019-performance-rules.md), [decision 0007](docs/decisions/0007-songs-and-singers-in-folders.md)

## I15: Arrangement as scores and a player model
Benefit: the band's parts are ordinary instrumental scores, so an arrangement can be written and changed like the song.
Deliver:
- The harp, strings, whistle and pipes parts of Danny Boy as scores in `songs/danny-boy/`.
- A player model for each instrument family that turns a part into events: lay-back, timing spread, roll spread, velocity from dynamics, ring and damping. The player parameters live in the performance file.
- Instrument instances as data in `instruments/<name>/`, like singers; each instrument family stays code.
- What the player model does not produce, held as per-note overrides in the performance file; the build reports how many there are for each part.
- Remove the Danny Boy arrangement code from the band.
- A short second audio production with a different singer, metre and duration, a repeated lyric and an instrumental passage.
Docs: none
Publishes: none
Acceptance:
- Compare instrumental onsets, roll spreads, velocities, damping and rendered audio against the pinned reference.
- All Danny Boy-specific audio data comes from `songs/danny-boy/`. The production can select declared reusable assets.
- The second production builds through the ordinary score-to-mix path using only its own production inputs and declared reusable assets.
- The build reports the number of per-note overrides for each part.
- `make verify` passes.
Read first: [description model](docs/knowledge/description/model.md), [score format evidence](docs/knowledge/description/score-format.md), [decision 0019](docs/decisions/0019-performance-rules.md)

## I6: Feasibility measures
Benefit: problems a listener would hear are predicted from the plan before anything is rendered.
Deliver:
- The per-syllable feasibility test over `build/perf.json`: open time, target attainment and consonant floors.
- Plan measures recorded beside each listening verdict.
- Calibration on one set of I5 listening examples and validation on reserved examples. Report misses and false alarms. Record synthesis and mix faults separately from timing shortfalls.
Docs: none
Publishes: none
Acceptance:
- The report relates syllable findings to the reserved line verdicts, describes the failures the check detects and evaluates the result against the minimum agreed after I5.
- Whether `keepcons` becomes the default timing is decided from the measures.
Read first: [performance feasibility](docs/knowledge/performance/feasibility.md), [consonant timing](docs/knowledge/performance/consonant-timing.md), [listening verdicts](docs/knowledge/performance/listening-verdicts.md)

## I7: Compromise inventory in data
Benefit: every reduction the singer makes is chosen by cost and explained, instead of firing at fixed gates.
Deliver:
- One declared inventory merging the connected-speech catalogue, the timing and phonation compromises and the singing habits, each with id, source, cost and examples.
- Replace fixed gates with the feasibility test. Use a per-word stacking cost and a deterministic greedy solver that selects the lowest-cost permitted candidate at each step with a stable tie-break.
Docs: none
Publishes: change `bide_<version>.html`
Acceptance:
- No fixed gate remains in `src/concert/diction/connected_speech.json`.
- Every compromise applied in a build is logged with its cost, reason and resulting feasibility.
- The build is reproducible byte for byte.
Read first: [compromise inventory](docs/knowledge/performance/compromise-inventory.md), [performance feasibility](docs/knowledge/performance/feasibility.md), [decision 0001](docs/decisions/0001-feasibility-units.md), [decision 0002](docs/decisions/0002-time-borrowing.md)

## I8: Permission layers
Benefit: an accent, a singer or a performance can forbid, permit or require a compromise, and the result is predictable.
Deliver:
- Forbid, permit and mandate in the accent, singer and performance files, resolved accent over singer over performance.
- The emphasis mark in the song interpretation.
Docs: none
Publishes: none
Acceptance:
- Tests show each precedence case resolving as decision 0003 states.
- A word under the emphasis mark gets no weak form and no stacking. Combined tests show how permissions and emphasis affect candidate selection and identify the governing rule.
Read first: [performance feasibility](docs/knowledge/performance/feasibility.md), [decision 0003](docs/decisions/0003-permission-precedence.md)

## I9: Preflight plan check
Benefit: before a render, the user sees each unresolved shortfall and the remedies ranked by the search policy.
Deliver:
- Run the solver over the whole song. Report each shortfall’s place, size, attempted compromises, reason for the outcome and remedies ranked under the search policy. Identify remedies that require consent.
- Warn by default; a strict mode that refuses.
Docs: none
Publishes: none
Acceptance:
- A deliberately infeasible test score reports a shortfall and a remedy in both modes. Strict mode exits with failure.
- The Danny Boy build passes preflight, or its warnings are accepted by the owner.
Read first: [performance feasibility](docs/knowledge/performance/feasibility.md), [decision 0004](docs/decisions/0004-shortfall-default.md), [decision 0005](docs/decisions/0005-plan-check-listen.md)

## I16: Performance rules
Benefit: a performance comes from a few rule weights and the score's own marks, so a new song sounds performed without hand-tuned tables.
Deliver:
- A rule layer in the performance: phrase arch, final ritard, punctuation, duration contrast, high-loud and melodic charge, each scaled by a weight.
- Weights fitted to the Danny Boy overrides. What the rules cannot reproduce stays as overrides, and the build reports how many remain against the number they replace.
- Mood presets: each mood label maps to rule weights and voice colour.
- A listening aid that renders a line with one rule at zero, at its weight and exaggerated.
Docs: none
Publishes: change `bide_<version>.html`
Acceptance:
- The owner judges the rule-driven Danny Boy at least as good as the previous release at 1.0×, and the verdict is recorded in listening verdicts.
- The build report shows fewer comparable overrides than the pinned baseline. The second production responds to a change in score markings or rule weights.
- The build is reproducible byte for byte.
- `make verify` passes.
Read first: [description model](docs/knowledge/description/model.md), [listening verdicts](docs/knowledge/performance/listening-verdicts.md), [decision 0019](docs/decisions/0019-performance-rules.md)

## I17: Singer profiles in measurable quantities
Benefit: a singer is described by quantities that can be measured from a real voice, and the description stays valid when the engine changes.
Deliver:
- Singer profiles state a formant table per vowel, pitch range, register transitions, vibrato rate and extent, breathiness and agility.
- Units and tolerances for measurable fields. Derive engine settings by extending the vowel-shape fit and document the settings that require explicit defaults.
- Personas as presets of named perceptual controls, such as tension, breathiness and age, over a profile.
- The score check tests each part's range against its singer or instrument.
Docs: none
Publishes: none
Acceptance:
- Steady vowels and vowel transitions meet the agreed fit tolerances and listening criteria. Settle any requirement for exact legacy regeneration before implementation.
- A test score with a note outside the singer's range gets a range report from the score check.
- `make verify` passes.
Read first: [singer profile](docs/knowledge/singer-profile.md), [description model](docs/knowledge/description/model.md), [decision 0020](docs/decisions/0020-measurable-singer-profiles.md)

## I21: Pub-band instruments for Wild Rover
Benefit: the Wild Rover arrangement has the sound and playing of a small Irish pub band.
Deliver:
- Audition the existing bowed-string model as a fiddle. Add reusable fiddle settings or model changes where the audition shows a need.
- Provide an acoustic guitar model and playing controls for strummed chords and damping. Provide a bodhrán model and an unpitched part. Keep the instrument models reusable across songs.
- Support the bodhrán notation needed by this arrangement through ABC import and MusicXML round trip. Broader unpitched notation and guitar tablature remain in I19.
- A short Wild Rover production with one verse and chorus, using fiddle, acoustic guitar and bodhrán. Use the existing whistle for fills where the arrangement calls for them. Run the score check and preflight before rendering.
Docs: none
Publishes: none
Acceptance:
- Import and round-trip the excerpt's parts through the score model. Check that the bodhrán part retains its unpitched events and their metric positions.
- The ordinary audio build renders the excerpt from the declared score, arrangement and performance. The owner accepts the sound and playing of the band before the full I10 render.
- `make verify` passes.
Read first: [architecture](docs/knowledge/architecture.md#band), [score format evidence](docs/knowledge/description/score-format.md), [decision 0019](docs/decisions/0019-performance-rules.md)

## I10: Wild Rover
Benefit: a second song, sung by the baritone in the Irish accent, built by the same song-neutral pipeline.
Deliver:
- An audio production definition in `songs/wild-rover/` selects its score, arrangement and performance. Write its score and arrangement in ABC.
- The pub-band line-up and playing established in I21.
- The baritone's permissions and the style's mandates.
- Preflight run before the full render.
Docs: change README.md
Publishes: add Wild Rover audio in the agreed release format
Acceptance:
- The owner accepts the verse-and-chorus render from I21 before the full render.
- The ordinary production entry point builds Wild Rover audio without song-specific engine code. Confirm the release audio format before publication.
- Preflight passes, or its warnings are accepted, before the full render.
- The score check passes, or its warnings are accepted, before the full render.
Read first: [description model](docs/knowledge/description/model.md), [open questions](docs/knowledge/open-questions.md), [decision 0007](docs/decisions/0007-songs-and-singers-in-folders.md), [performance feasibility](docs/knowledge/performance/feasibility.md)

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
