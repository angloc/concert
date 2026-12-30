# Concert I33 specification — offline prosody editing from authored sources

**Objective.** Reproduce the hand-written Rust work that let Concert open a production from its authored files, edit a singer’s prosody and synthesise the result offline in a browser. A user opening the bundled editor should be able to play Danny Boy immediately, select any bundled vocal part, and hear an edit. Row Home is the acceptance production for a complete voice-and-harp mix.

**Replacement criterion.** Work from the Python score, diction, performance, voice, harp and mixing sources. Reuse the maintained Rust DSP and singer compiler. Express the missing behaviour in named Rust types and functions with musical units and explicit inputs. The saved engine supplies expected outputs for comparison. The delivered engine must build and pass those comparisons after removing the mechanically translated runtime and the archived executable from the build checkout.

## Songwriter controls for stress and pronunciation

**Native [guide validation](user/formats-v1.md#native-production-input) is available. The shared engine can [audition phrase choices](knowledge/performance/sung-words.md#audition-a-phrase). The offline editor supports occurrence-specific readings on existing assignments. The catalogue carries the production guide for each voice into the offline singer. The syllable dropdown sets stress directly. A letter picker remains available for split spellings.** The original editor requirements below remain the baseline. The [songwriter tutorial](user/making-lyrics-sing.md) illustrates the new behaviour. [Decision 0037](decisions/0037-sung-word-stress.md) defines the separation of responsibilities.

An author can start with ordinary lyrics and the selected accent and lexicon. A separate pronunciation guide can supply a reading for a word or a particular occurrence. Keep the original spelling, punctuation, capitalisation and accents in the displayed lyric and score. Interpret marks only in the guide. Accept equivalent composed and combining accent marks. Ordinary capitals carry no instruction.

| Choice | Author's control | Required effect |
| --- | --- | --- |
| Word stress | Automatic, unstressed, secondary or primary on a syllable | An acute accent marks primary stress and a grave marks secondary stress. Unmarked vowels inherit. Explicit unstressed is a deliberate override. |
| Pronunciation | Automatic or a selected reading with hyphens between sung syllables | Distinguish `Càl-i-fór-nia` from `Càl-i-fór-ni-a`. Select a compatible pronunciation for the accent. Keep the specialist lexicon available. |
| Vowel connection | Automatic, glide or separate | Distinguish a quick slide into a vowel from two separately sung vowels. Allow an earlier or later change within a diphthong without adding a syllable. |
| Expressive emphasis | Automatic, subdued, normal, emphasised or strongly emphasised | Direct attention to a word or syllable in this performance. Keep the word's pronunciation and underlying stress available. |
| Musical accent | Written metre, pitch, duration, dynamics and accent marks | Retain the score. Keep timing and loudness editable independently. |

Show the selected part, verse, word and syllable. Preview the resulting division against the notes before applying it. A syllable can span several notes. If a new reading needs a different assignment, ask the author to resolve it, with the affected lyric and score position. Never silently move later words. Flag conflicting stress marks and unavailable readings. Suggest a rhythm change when the desired stress cannot be sung clearly within the available time.

The editor and native planner must agree on the effective reading and the source of each choice. Support audition, undo, redo, reset, save and reopen. Reset removes the local choice. Existing scores and portable edits remain readable. Preserve deliberate zero or neutral overrides. Use the [articulation design](knowledge/performance/sung-words.md) for timing, conflict handling and listening tests.

## Editing a sung performance

**Implementation in progress.** The offline editor now has phrase controls, one performance ruler and vowel handles. The bundled editor supports named performances, duplication and local recovery. This extends the [current editor](#editor-and-production-choices) before instrument work. It replaces the overlapping form controls described above. The [performance map](knowledge/performance/performance-map.md) defines how the editor and native planner share these decisions.

### What the songwriter sees

Keep the written lyric and faint written note boundaries visible throughout. Show the sung spelling on the ruler. Show phrase timing, tempo and dynamics above it. Hover highlights a syllable and gives a short summary without moving the page. Click, tap or use the keyboard to select it and open the articulation panel beneath the ruler. Keep the selection in view. Align the panel with the syllable where space permits. Zoom and scroll the same ruler on narrow screens. Keep the area beneath it for the current syllable. Group precise timing and gain values in a disclosure. Reserve space for inherited values, Reset and setting comments so moving the level slider leaves the following controls stationary. At phrase level, adjust tempo, phrasing and overall dynamics without losing local exceptions. Reserve the same time axis for possible later pitch, vibrato, portamento and breath controls.

Show the effective value and its source below each automatic control, for example **Inherited · Primary · pronunciation guide**, **Automatic · Normal** or **Not applicable**. Give an override a **Reset to …** action showing the result of removing that choice alone, with the other draft choices still in force. Refresh this information before Apply. A deliberate zero, unity, normal or value equal to today's default remains explicit until reset. A disabled setting must explain why. For instance, an onset set to zero might show **Reset to −95 ms**.

### Written and sung syllables

Keep three things distinct. The written lyric supplies spelling and source syllables. The performance supplies sung words and syllables. Note assignments supply pitch and time. A change in any one count need not change the other two.

| Operation | Sung result | What stays fixed |
|---|---|---|
| Join adjacent “I am” | One “I'm” lozenge spanning both pitches | Both written words and their notes |
| Contract “Heav-en” | One sung “Heav'n” | Original spelling and pitch path |
| Split a one-syllable “fire” | Two independently timed syllables, “fi-er” | One written note and its duration |
| Move a shared boundary | Give time to one syllable at its neighbour's expense | Outer limits and later words |
| Add a second vowel to “nia” | Two vowel targets under one stress and dynamics control | One sung syllable |
| Split “nia” into “ni-a” | Two syllables with separate stress, emphasis, timing and dynamics | The original note span |

The table describes the target design. The present editor offers a movable division and individual sound previews. Independent timing and gain for each half of a split are **not yet built**. Check whether the author can achieve the intended reading with a movable division and shared outer boundaries before adding more controls. Keep the existing onset gesture distinct from any future change to the shape of the attack.

Keep the original words above a joined lozenge. Offer **Join** at a boundary or on an adjacent selection, **Split** within a sung syllable and **Restore original** for an existing mapping. Distinguish reversing a join from inventing a new split. Suggest recognised contractions and divisions using the singer's accent. Allow a different sung spelling or a supplied pronunciation. Estimate the first division from the sounds, then let the author move it.

Before applying, show both spellings, divisions and counts, retained notes, proposed boundaries and affected overrides. Audition the candidate. Identify any unclear assignment, lost instruction or infeasible sound by word and written position. Let the author revise, explicitly reassign or set aside conflicting choices, or cancel. Never silently drop a choice, move a later word or change the score. Restoring the original must recover the source assignments and their individual overrides even after export and re-import.

### Stress and emphasis

Make **Syllable stress** the single direct stress control with Automatic, Unstressed, Secondary and Primary. Show the complete effective sung word, for example **Càl-i-fór-nia**, with hyphens between sung syllables. Click any syllable to select it. Bold the selected syllable and underline every explicit local stress choice, including unstressed and an explicit match to the inherited value. Use both styles together where needed. Announce selection, status and stress to screen readers.

An acute accent shows primary stress and a grave accent shows secondary stress. An unmarked syllable in this display sounds unstressed. In an input guide an absent mark still means inherit. Preserve the original orthography separately. Moving the primary stress displaces an inherited primary within the word. Show the result immediately and resolve conflicting explicit primaries before applying. Retain the letter and accent picker for free-text readings. Convert stress marks into the same structured choices once, without maintaining a second editable stress setting.

Keep **Expressive emphasis** independent. Default to the sung word, concentrating the effect on its natural stress. Allow a local syllable exception. A quiet primary stress and a long, light syllable must remain possible without rewriting the metre.

### Choosing expressive controls

Deliver the ruler, sound editing, stress, emphasis and vowel gestures described here. Authors must be able to compare a proposal with the applied reading in a complete line, undo it and recover the same reading from a saved performance. Keep lexical stress, syllable count and locked neighbours intact when emphasis changes. Hearing a change in gain alone does not establish that a word sounds more emphatic.

Review “Oh” in Danny Boy and both “bound for” and “bound once more” in Liverpool. Check the ending and the following word when shortening “bound”. Record where a requested interpretation is hard to hear or to achieve. Correct failures of the specified behaviour through the ordinary product process.

### Singer identity and musical expression

The [deferred programme](expressive-singing-research.md) asks whether a songwriter can change the cast and retain the intended emphasis, timing and connection, and whether a singer remains recognisable across different directions, words and pitches. For example, asking two singers to stress the same word should allow each to realise that emphasis differently. Recasting should preserve the written score, explicit edits and synchronisation cues. Report any infeasible direction to the author.

These are objectives for evaluating future proposals. The current editor, profile format and acceptance checks stand. Any adopted change must preserve saved readings and give consistent results in the native and offline hosts. No research result is required for release.

### Timing and dynamics on the ruler

| Gesture | Effect |
|---|---|
| Drag the left edge | Move the performed onset while keeping the release |
| Drag the right edge | Move the end of the whole sound, including closing consonants |
| Drag the body | Move both edges by the same amount |
| Drag a shared boundary | Adjust both adjoining syllables together |
| Drag the vertical rod | Adjust loudness continuously against musical dynamic markings |

The width represents sung duration. A join occupies a single span. A split has two selectable parts and a draggable division. Stop body moves at neighbouring spans. The left edge can move a shared boundary when the preceding release is automatic. Preserve explicit releases. Leave genuine gaps visible. A gap can contain silence or a planned breath. A rest in the score remains visible. Show the onset deviation, release and duration in milliseconds and the local level adjustment in decibels. Editing a readout and dragging its control must produce the same result. Keep beat and bar snapping, Shift bypass, keyboard adjustments and independent resets. Preserve the effect of musical dynamics on vocal character when adjusting gain. Do not apply an onset shift or gain twice.

### Shaping the vowel

Show opening consonants, available vowel time and closing consonants. Let the engine budget consonants and show the resulting durations. In “bound once more”, keep room for the final **nd** and the following words. Warn if shortening the whole syllable would prevent a clear rendition.

Place a vowel menu at each end of the vowel interval. Offer Automatic, plausible alternatives for the current sound and accent, then the singer's remaining supported targets, labelled with familiar example words. Let the author audition each at the note pitch. For a single vowel show **None** at the second end and disable the transition. Distinguish explicitly choosing None from returning to Automatic.

Use two handles for the start and finish of the movement between sounds. Dragging the band moves both handles without changing its width. Show the midpoint and duration as percentages of available vowel time and in milliseconds. For a 600 ms vowel, a 50% midpoint and 30% transition give a 210 ms hold, 180 ms movement and 210 ms hold. Keep the handles ordered and inside the vowel. Explain physical limits rather than promising an instantaneous change.

For “bound”, moving the band later sustains the first sound longer. For “nia”, distinguish a short approach into a vowel, movement between two sustained sounds and an actual split. Keep a diphthong's natural movement available. Leave any dip in energy or renewed attack automatic initially. Listen before deciding whether to expose separation independently.

### Saving and recovery

Give each named performance its own cast, edits, undo and redo history and last selected singer, line and syllable. Switching singer or song must preserve that state. **Duplicate performance** starts an independent interpretation. One completed drag or applied operation makes one undo step. Support Undo, Redo, Ctrl+Z, Ctrl+Y and Ctrl+Shift+Z, preserving normal text editing inside inputs.

Autosave locally after committed edits, undo and redo. Offer recovery on reopening. Show when storage is unavailable, full or incompatible, and keep editing and JSON export available. A moved or replaced offline HTML file may lose access to the browser's previous storage. Download or copy one versioned JSON document containing the score, all performers' authored choices and reversible mappings. Support opening and pasting it elsewhere. Keep selection, display formatting and history out of the portable musical document.

## What was lost and what survived

| Stage | Evidence and scope |
|---|---|
| I31, through `fa67443` | The hand-written Rust vocal synthesiser, phoneme and edit processing, harp renderer, room processor and stereo mixer survived. They could render prepared inputs. The gap for I33 was producing those inputs from authored files in the browser. |
| Original source-file editor | The conversation recorded local I33 commit `8c61b4a`. It reported a 38,294-byte HTML shell, a separate 989,040-byte reusable Wasm engine and 7,893 bytes of extracted Row Home source files. This was the configuration to which the roughly 100 KB HTML target applied. |
| Bundled editor and singer compiler | The brief then changed to a self-contained production chooser with Danny Boy selected, all authored resources, compiled voices and the engine embedded. The saved working HTML was 1,705,447 bytes. Its Wasm, JavaScript, resources and eight voice files survived. The original hand-written I33 Rust and native compiler source were lost. |
| Recovery through `eeff4e5` | A new native Rust compiler reproduced all eight voice files. An interim engine used mechanically recovered Rust for parts of planning, instrument preparation and mixing. It reproduced the saved audio. The requested rewrite replaces those parts. |

## Inputs and ownership

A production manifest identifies a song, arrangement and cast. Resolve the song’s ABC score, lexicon, performance directions and cues, the arrangement score and part assignments, and the named singer, accent and instrument resources. Preserve resource-relative paths. An ensemble singer can use a different ABC staff or sing only designated sections. In the current editor a prosody edit belongs to the selected production, vocal part and line anchor. The [proposed editor](#editing-a-sung-performance) adds named performances and sung assignments within that scope.

Python can package releases, enumerate resources and run verification. The saved bundled page included a line catalogue with lyrics, syllable starts, bars and phrase arcs, plus a mapping from cast entries to source paths. Preserve that observable interface. The browser must be able to derive the actual synthesis controls from the sources and edits. Shipping pre-rendered audio, prepared phrase packets, per-frame pitch tracks or a prepared stereo mix would defeat the source-file requirement.

## Rust behaviour to reproduce

| Responsibility | Required behaviour | Python reference at [a0a7c72](https://github.com/angloc/concert/tree/a0a7c72dcdaa319f21e4c60430808b305547c2a3) |
|---|---|---|
| Score and cast resolution | Select the intended named ABC part. Read tempo, metre, unit length, key signature, accidentals, rests, note lengths, chords, ties, bar positions, dynamics and the decorations used by the bundled scores. Accept ordinary metadata such as the composer field `C:`, which previously broke Play. Preserve lyric-to-note alignment, including pickups, syllables spanning notes and section-restricted singers. | `src/concert/score/`, `src/concert/tempo/`, `src/concert/performance/production.py`, `score.py` |
| Diction | Look up a word in the song lexicon and resolve its stressed lexical vowels through the selected accent. Apply consonant mappings, optional rhotic R and word-final substitutions. Split the resulting phones into onsets, nuclei and codas by the legal-onset rules. Preserve the association with the written syllable. | `src/concert/diction/lexicon.py`, `phones.py`, `connected.py` |
| Vocal planning | Convert score positions to performed seconds. Apply the timing and loudness edits, plan phoneme boundaries, then derive pitch, level, tension and breath controls. Preserve seeded variation, the singer’s range and vibrato settings, transposition and the selected rendering mode. Feed the existing Rust voice synthesiser. | `src/concert/performance/perform.py`, `src/concert/voice/persona.py`, `gest.py`, `tuning.py`, `engine.py`; packet reference in `benchmarks/i31_curve_packet.py` |
| Harp and full production | Resolve the arrangement, performed onsets, velocity, articulation, arpeggiation, damping and seeded player variation. Prepare plucks, soundboard and sympathetic strings from the instrument design. Put the vocal and harp stems on the same sample clock and apply the existing stage placement, room, dynamics and mastering. | `src/concert/band/arrange.py`, `render.py`, `harp.py`, `src/concert/mix/`; reference in `benchmarks/i31_production.py` |
| Browser execution | Keep a reusable Wasm instance in a worker for the selected cast entry. Open authored sources, report supported modes or a useful error, render a line or mix, and return stereo PCM at 44,100 Hz for Web Audio. Switching production or singer invalidates the old result. | Browser contract in `web/prosody/source.js` and `source-worker.js` |

**Two render modes matter.** A singer preview uses the written vocal line, that singer’s compiled postures and the current line edit. It omits the detailed production-performance overrides. A full Row Home render uses the performance and arrangement, applies the edits on the production clock, and includes the harp and stereo processing. A preview cannot stand in for a production-mix acceptance test.

The bundled worker opens with `{entry, files, voice, compiled}`. For a preview it receives `{line, edit}`. For the full mix it receives the edit map keyed by line anchor. Preserve the working worker and editor interfaces while replacing their implementation. WebCLAP was considered as a possible extension. I33 had no plugin dependency.

## Reusable compiled singers

Compile a singer once from its profile, tract geometry, formant targets and inherited posture priors. Preserve the deterministic search and calibration defined in `src/concert/voice/fit.py` and `tract.py`. The same compiled singer serves multiple songs and accents. Prosody changes affect the performed line and can reuse the calibration. Changing the singer design must propagate through recompilation into the audio.

The approved format has a four-byte ASCII `CSV1` header followed by 20 records. Each record contains ten little-endian unsigned 16-bit articulator coordinates in the order `J X Y TR TT BP LA LP LH EP`, then the first resonance in whole hertz as another unsigned 16-bit value. Coordinates are quantised in steps of 0.0001 and encoded relative to each coordinate’s lower bound. The sound order and bounds are fixed in `crates/fit/src/lib.rs`. Each voice occupies **444 bytes**, or **3,552 bytes for all eight**. Preserve byte compatibility. The conversation did not establish an equivalent compiled-instrument format.

## Concise authored performances

Store a single final intended value when a note needs an explicit override. In the recovered harp implementation, `final_velocity` takes precedence over the nominal dynamic and player variation. Still consume the seeded random draw so later notes retain their performance.

The conversation recorded the Danny Boy cleanup as removing seven negligible velocity overrides and 436 timing corrections. It treated a velocity difference of 0.005 as negligible and filtered timing differences below 0.1 ms on the performed clock. It retained 313 explicit final harp velocities at three decimal places. Repository versions confirm the performance file shrank from **108,868 to 80,260 bytes**. These are historical migration decisions. The discussion also proposed perceptual treatment of pitch and a fastest-realistic-tempo rationale. It did not settle a pitch threshold or a universal BPM ceiling.

## Editor and production choices

Use vanilla JavaScript, classless semantic CSS and the existing web components with minimal shadow DOM. The production wrapper owns song and singer selection, the edit document, rendering and playback. The line editor owns the editable syllables. Preserve drag and keyboard controls for onset and loudness, snapping to bar lines and subdivisions with a Shift bypass, undo, redo and reset. Preserve opening or pasting prosody JSON and copying or downloading the edited document. The accepted default dynamics step was 2 dB.

Bundle all required resources and one reusable Wasm engine into the downloadable HTML. Opening it from disk must require neither a network connection nor an upload. Offer only vocal parts in the singer selector and show the choice when a production has several singers. Offer the full-mix control when the engine reports support.

| Bundled production | Vocal selection and available lines |
|---|---|
| Danny Boy, default | female, 16 |
| The Leaving of Liverpool | tenor, 32 |
| Row Home | baritone, 2, plus full production mix |
| The Wild Rover | baritone, 32 |
| The Wild Rover ensemble | lead tenor, 32 • second tenor-2, 16 • middle baritone, 16 • low bass, 16 |

This gives **five production entries, eight vocal selections and 162 line previews**. Full ensemble mixes for every production were a broader ambition. The verified full-mix scope was Row Home.

## Acceptance and evidence

1. **Independent build.** Build the native singer compiler, Wasm and offline page from two clean checkouts using pinned dependencies. Compare outputs byte for byte. Remove the archived engine and translated crate for the final rewrite test. Preserve source and tests in Git and verify a fresh clone of the saved result.
2. **Calibration.** Regenerate all eight CSV1 files and compare them byte for byte with the approved files. Increase the baritone’s first formant target for `O` by 20%, recompile and verify that both the voice file and the Row Home waveform change. Restore the design and recover the original result.
3. **Audio parity.** Compare all 162 previews with the saved editor at the worker output. Hash the complete Float32 left channel followed by the complete Float32 right channel. Require finite samples, equal channel lengths and matching frame counts and hashes. Run representative previews in routine CI and retain the exhaustive comparison for the rewrite.
4. **Full-mix regression.** Both Row Home mixes must contain **441,000 frames per channel**. The unedited SHA-256 is `76c2ed271119e930f7bae2d7681cffc02513a02d75de2439dcf93aa57a9523d7`. For line `2:0`, set the three syllables to beats `0, 1.125, 2` and levels `mp, f, mp`. The edited SHA-256 is `03edd7416960c946397f5c82c282a4221f4006a5d3cb0a83a88962ecd309086e`. Preserve the established native/Python stage parity tests separately.
5. **Offline interaction.** In a browser with networking disabled, open the file, preview Danny Boy, switch ensemble singers, edit and reset a line, then play the original and edited Row Home mix. Confirm that playback uses the active selection and no HTTP requests occur.
6. **Quality and speed.** Enforce the 95% gate independently for each language and aim for headroom. Measure cold open, first render, warm replay and edited render separately on the same browser and machine. Earlier trials reported that compiling singers reduced first-mix time from 27.4 s to 4.75 s. A later same-host comparison measured a 0.72 s median warm mix on the saved engine and 1.35 s on the mechanical reconstruction. These are comparison points, not portable pass times.

**Reference material.** The recovery branch is `i33-source-rebuild` at `eeff4e5`. The saved-engine checkpoint is `169065f`. Its original bundled HTML digest was `c130a5d57f826940bce12ecbf755fee6d349df878c1674ba132708bc7e877d0a`. The subsequently rebuilt HTML attached to this conversation has digest `d12fb8c4cf8b52440feef5e642740e20d82848b53ed1464b5dc20b17796c209a`. Use `benchmarks/fixtures/editor-pcm.json` and `baseline/tests/verify_editor_engine.mjs` for the audio comparisons. The recorded coverage at recovery was 95.97% Python, 97.18% native Rust and 96.71% JavaScript. Six playback checks still required an environment permitting the private PulseAudio socket.

## Rebuilding and checking the editor

Run `make bundled-editor` to generate `build/production-prosody.html` from the authored productions and handwritten Rust. The native compiler calibrates each singer at build time. The browser worker resolves the line, applies edits and generates PCM locally. Open the HTML directly from disk.

Run `make verify-editor` for the eight calibrated voices, a changed singer design, representative lines from every vocal selection and both Row Home mixes. For the [full comparison](knowledge/production-parity.md#repertoire-comparison) with native production auditions, include the native engine. The historical reference below predates the full vocal plan. Differences in solo lines require listening review.

```sh
node baseline/tests/verify_editor_engine.mjs build/production-prosody.html --native build/editor-engine/release/concert-native --all-lines > build/editor-pcm-all.json
diff -u benchmarks/fixtures/editor-pcm-all.json build/editor-pcm-all.json
```

At recovery, all 164 stereo PCM signatures matched the supplied original. The offline Chromium interaction check exercised Danny Boy, ensemble singer selection, editing and resetting Row Home, and replay of its stereo mix with zero HTTP requests.
