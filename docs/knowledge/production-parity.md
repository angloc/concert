---
type: reference
title: Rust production parity
description: End-to-end parity and runtime measurements for the prepared Row Home production.
---

# Rust production parity

## Prepared packets

The ten-second Row Home production has a baritone, a harp and the default stereo room. The prepared packet is the historical reference. The [native command](performance/audition-evidence.md#authored-row-home) now resolves the score at run time and shares the worker’s Rust mixer. The offline editor sends changed syllable starts and dynamics to the Rust phrase planner and remasters the complete mix.

The Python baseline and the Rust outputs use the same audio clock. The comparison covers the original production and a revised timing plan. Both Rust hosts matched the Python floating-point stereo master with a peak sample residual of `5.96e-8`. The original native WAV matched the Python 16-bit master within one least-significant bit. The CI check also sends the exact packet from an offline browser edit to the native command and compares both hosts' revised audio.

| Path | Original full render | Time to first listen | Observed peak memory |
| --- | ---: | ---: | ---: |
| Python on Linux, reusing fitted shapes | 32.91 s to write the WAV | 32.91 s to WAV available | 380.5 MiB maximum child RSS |
| Native Rust on Linux, prepared packet | 2.63 s renderer time | 2.78 s to WAV available | 84.1 MiB process RSS |
| Rust Wasm in headless Chromium, prepared packet | 4.62 s renderer time | 5.52 s from Play to original playback, 4.92 s after an edit | 95.1 MiB Wasm linear memory, 668.4 MiB sampled browser process-tree RSS |

These are single-run measurements. The Linux Python command includes score resolution and WAV writing. The Rust renderer timings begin after packet decode and stop before host output handling. The browser's playback timing includes worker startup and producing the audio buffer. Its process-tree RSS includes Chromium outside the audio worker. Python has no in-browser baseline. Voice fitting took 219 s in the cold reference build and is excluded from these runtime comparisons.

`make rust-verify` checks the original and edited application paths against the short reference. Prepared harp packets and the [shared plucked-string model](performance/audition-evidence.md#plucked-strings) use the same renderer.

## Interpretation in a mix

The [expression resolver](../../crates/engine/src/expression.rs) supplies the [structure report](../user/formats-v1.md#inspect-the-interpretation). Both hosts share a clock for voice, rests, [plucks](performance/audition-evidence.md#plucked-ensemble), [bows](performance/audition-evidence.md#bowed-sections), [whistle](performance/audition-evidence.md#low-whistle), [pipes](performance/audition-evidence.md#reed-pipes), [drum](performance/audition-evidence.md#frame-drum) and [steps](performance/audition-evidence.md#footfalls). Vocal delays leave it intact. Reusing phrases requires matching settings, map, inputs and random state.

Absent and version-only performances use automatic interpretation. See [harp overrides and profile checks](performance/audition-evidence.md#harp-directions-and-profiles). The mixer needs calibrated phrase inputs and a single written tempo. It enables lexical articulation on sparse inputs and takes vibrato ranges from the singer. For a sparse performance the default harp player uses seed 0, timing spread 0.006 seconds and velocity spread 0.012. An existing fully labelled performance retains its player settings and opt-in articulation. Direct sounds default to centre. Individual seats override family angles. Room reflections retain their positions.

The [worker comparison](../../baseline/tests/verify_editor_engine.mjs) checks the directed Row Home mix against its audio reference. It also feeds both hosts one continuous vocal. Each of the two inferred phrase endings lasts an extra 0.055 quarter notes by default. At 90 beats per minute this adds 3,234 frames at 44.1 kHz, giving 444,234 frames. The zero-slowing pass uses the [steel-string profile](performance/audition-evidence.md#guitar-profile-switching) on both hosts and restores the written 441,000 frames. The directed performance still places the interlude at four seconds.

## Singer checks

The editor, native audition and mix share the [singer resolver](../../crates/engine/src/preview/singer.rs). Agreement between these hosts alone cannot detect an omitted setting. The [audition tests](../../crates/engine/tests/audition.rs) vary the register adjustment, breath noise, variation seed and formant tuning individually. They also check an anchored persona and an allowed and excessive slide. The [diction check](../../benchmarks/verify_diction.py) compares a persona with its source and track settings calculated independently by Python. Both sets of instructions use the same native renderer. The permitted peak sample difference is 0.000001. This tests interpretation of the controls. Full Python production audio has a separate comparison boundary.

Routine verification uses a short tenor example. After `make prosody`, run the expanded comparison for the ageing and ghost personas on all eight profiles with the existing diction suite.

```sh
CONCERT_NATIVE=build/editor-engine/release/concert-native uv run --locked python benchmarks/verify_diction.py build/editor-engine/wasm32-unknown-unknown/release/concert_wasm.wasm --all
```

## Repertoire comparison

After `make prosody`, run `node baseline/tests/verify_editor_engine.mjs build/production-prosody.html --native build/editor-engine/release/concert-native --all-lines` for every directed line and both short mixes. Repeat with `--automatic` to remove expressive settings from the vocal parts. The automatic pass retains phrase starts, verse numbers and mood labels for the cast. It keeps instrumental section names, positions and written lengths so that section cues resolve, while omitting performed lengths and cadence stretches. The native preview receives the worker’s exact input. This second pass checks individual singers only. Routine verification uses the shorter directed sample.

The full directed pass also checks both Liverpool lines at `7:0` and `19:0`. It checks weak standalone “for” and primary stress on the third syllable of “California”. It compares four edits against the native preview at each position. The shorter release must preserve the next onset. The early and late vowel changes must give distinct samples. Splitting “nia” must produce two units with the original endpoint. These extra checks run only with `--all-lines`.

The [historical signatures](../../benchmarks/fixtures/editor-pcm-all.json) cover 162 solo lines and two Row Home mixes. With the corrected loudness model all 162 solo lengths and hashes differed from the historical reference. Both mixes kept their original lengths and changed hashes. The directed pass matched all 12 short signatures including both mixes. Across 162 solos per reading the peak absolute sample difference between worker and native stayed below 3 × 10⁻⁸ directed and 1.5 × 10⁻⁸ automatic. Compare hosts on the same inputs before judging the changes by ear. Preserve the historical file until the listening review accepts a replacement. The short [CI reference](../../benchmarks/fixtures/editor-pcm.json) is a separate check.

## Ending edit comparison

Repeat the [Row Home control](performance/listening-verdicts.md#cycle-variation-and-phrase-length) on the first directed solo. Keep the accent, colour, pitch and seed unchanged. Compare final stretch 1 with 1.001 and 1.055. Use the matching profile and compiled voice in both hosts. For the original column use the unmodified profiles at commit `d5a57ba`. For the trial columns use [independent variation](singer-profile.md#ending-edits) at `24c7d78`, before the loudness correction changed. Read the first unequal zero-based sample in each pair of 44.1 kHz float32 previews before WAV scaling.

| Singer | Original, either stretch | Trial, 1.001 | Trial, 1.055 |
| --- | ---: | ---: | ---: |
| Baritone | 6,408 | 81,361 | 81,350 |
| Tenor | 6,396 | 81,365 | 81,365 |

The extensions added 31 and 1,619 samples respectively. Both hosts found the same boundaries. Repeated native trial renders matched exactly. Peak absolute native versus worker difference across the six trial previews was below 3 × 10⁻¹¹. In a separate control, splitting the random streams alone left the changing dynamics curve measurable from sample 6,406 for baritone at 1.001. Holding the curve flat moved that difference to sample 81,360.

At `24c7d78` all eight singers matched the approved trial at written pitch and four semitones lower. With a stretch of 1.001, seven singers preserved the first 1.8 seconds in both keys. Bass diverged at sample 51,507 at written pitch and 51,497 in the lower key. In the lower key, changing only the tract length from 18.1 to 16.3 cm moved the first difference to 81,361. Disabling only loudness correction moved it to 86,911.

The [Rust renderer](../../crates/voice/src/output.rs) and [Python reference](../../src/concert/voice/engine.py) measure the vowel on the audio clock. Estimating 985 tract frames per second let the target level for the second “row” include part of “home” on the longer bass tract. Both renderers now select target frames by timestamp within the same inset vowel window, including its start and excluding its end. For a window shorter than a frame with no timestamp inside, they use the containing frame.

Repeat with the matching compiled voice for each profile. Across both keys and stretches, the first changed sample ranged from 81,346 to 81,442. For bass at 1.001 it was 81,374 at written pitch and 81,355 in the lower key. All 48 native and worker pairs agreed within 1.5 × 10⁻⁸ on a full scale of one. The 12 short reference hashes changed with the correction and all lengths stayed the same.

The [audition regression](../../crates/engine/tests/audition.rs) uses bass four semitones down to keep all notes in range. It checks the unchanged first 1.8 seconds and the changed ending with two renders. Keep the full cast comparison outside routine CI.

## Individual directions

Use the [repertoire comparison](#repertoire-comparison) on the first solo lines and both California lines. For the previous directions use the performance files at `d5a57ba` with the renderer at `24c7d78`. Compare automatic, previous and revised readings at one playback gain. For each single control check remove only that direction from the previous reading. Compare the worker's inspected syllables and 44.1 kHz samples before scaling. The [listening decision](performance/listening-verdicts.md#automatic-and-directed-solo-readings) retains the revisions.

| Word and written position | Direction and evidence |
| --- | --- |
| Liverpool “Stage” at `4:3` | Keep the 100 ms delay. Removing it changed the opening line. Removing the AY glide advance alone gave identical samples on all three Liverpool lines. |
| “For I’m bound” at `7:0`, `7:1/2`, `7:5/2` | Keep the softer pickup, contraction, timing and emphasis. The vowel of “bound” lasts 543 ms. |
| “I’m bound once more” at `19:0`, `19:1/2`, `19:1`, `19:5/2` | Keep both early entries and the emphasis on “bound”. Its vowel lasts 189 ms. “Once” and “more” retain their written starts. |
| “for California” at `7:3` and `19:3` | Drop the −3.5 dB cuts on “for” and “i” and the +4 dB boost on “FOR”. Both standalone words remain weak. Primary stress and the 300 ms advance remain at `8:5/2` and `20:5/2`. The final vowels at `8:3` and `20:3` still last 262 and 347 ms. |
| Wild Rover “I’ve” at `1:5/2` | Let the solo opening inherit its dynamics. Removing just the local arc reproduced the revised line exactly. Keep the verse colour, later word permissions, chorus releases and separate ensemble arrangement. |
| Danny Boy “Oh” at `3:5/2` and “boy” at `4:0` | Keep the directed reading. It lasted 3,568 samples longer than automatic (81 ms). Removing the pickup tempo settings alone shortened it by 1,804 samples. Removing the 40 ms delay on “boy” changed samples from 60,756 without changing length. The breath length alone had no effect on this isolated preview. |

All three revisions preserved syllable boundaries, vowel lengths and stress. Their whole-line RMS levels fell by 0.42, 0.53 and 0.54 dB respectively. The other nine short checks, including both mixes, matched the approved trial exactly. Keep these comparisons outside routine CI.

## Articulation checks

For each Liverpool line play the directed reading followed by the four edits in the full verification loop. Each starts from the same reading. At `7:0` and `19:0` a release 160 ms before the written end shortened “bound” by 54 and 70 ms respectively. The two glide intervals span 15–40% and 60–85% of the vowel. The split divides “ni-a” at 40%. Both following onsets and both final endpoints stayed fixed.

In offline Chromium at 390 × 844 with emulated touch, repeat the following before and after resuming a named performance. Shorten “bound” on the first line, apply, undo and compare the playback samples. Undo restored identical PCM. Moving the shortened span stopped at its neighbour. A second touch on the endpoint during a band drag followed by cancellation restored the original 53% start. Dragging gain kept the panel below in place. The split divider moved from 43% to 64%. The [editor tests](../../tests/e2e/test_prosody.py) also checked independent copies and transfer of a four-singer cast.

## Authored requests

`concert-native OPERATION INPUT [OUTPUT]` reads one score or JSON request from a file or from standard input with `-`. Failures produce a diagnostic on standard error and a non-zero exit status. The [engine](../../crates/engine/) owns the request types. The [offline worker](../../src/concert/prosody/source-worker.js) shows how to assemble them from the bundled resources.

| Operation | Request | Result |
| --- | --- | --- |
| `check` | Production path with optional repeated `--resource-path` and `--json` or [`--structure`](../user/formats-v1.md#inspect-the-written-clock) | [Check report](../user/formats-v1.md#check-report). JSON includes failures on standard output. Human errors go to standard error. |
| `catalogue` | Original ABC, MusicXML or MXL bytes | JSON title and parts with IDs, names, bar counts and written note counts |
| `resolve`, `plan` | `PhraseSources` with ABC voice ID, lexicon, accent and score coordinates | Written syllables or timed phones on standard output as JSON |
| `fit` | `SingerDesign` with profile and resolved targets | Compiled singer file |
| `preview` | `Preview` with singer, arc and line | Mono audio file |
| `mix` | `Production` with phrases, arrangement, instrument, optional `additional_players` and performance | Stereo audio file and performed phone events on standard output as JSON |

Audio files contain little-endian 32-bit floating point samples at 44,100 Hz, left channel followed by right for stereo. The [mixer](performance/audition-evidence.md#segment-continuity) supports 240 seconds. The editor loads precompiled singers.

`make editor-diction-verify` [compares native check](../../benchmarks/verify_check.py) with Python for equivalent ABC and MusicXML, bundled productions and invalid references, including both streams and exit status in a temporary directory with an empty executable search path. It also compares both hosts with the Python score and phone planners. `make verify-editor` loads the compressed Bach score through the embedded `score_catalogue` Wasm export with no imports, compares its output byte for byte with the native catalogue and checks all 165 note entries. It compares the first available line of each cast selection and both Liverpool “bound” lines against native production auditions. It captures the packaged worker's actual input and compares a native preview and both Row Home mixes. Phone events and frame counts must match exactly. Each sample must agree within 0.000001 absolute amplitude. The worker must also reproduce the [saved PCM signatures](../../benchmarks/fixtures/editor-pcm.json) exactly. The edit moves the second syllable by an eighth of a quarter note and sets it to forte. Reset and replay must recover the original signature. The [session test](../../crates/engine/tests/audition.rs) checks that this edit reuses the second phrase and that a changed calibration invalidates it.

## Handover to Rust

For each row, capture a small input and its Python result, identify the reference command, source revision and settings with the fixture, then run both paths. Switch each caller once its results match. Retain the independent fixture and remove Python code and tests only when no caller or unique assertion depends on them.

| Operation | Reference | Required agreement |
| --- | --- | --- |
| Load and check | `concert check` on equivalent ABC and MusicXML and invalid variants | Exact positions, parts, lyrics, marks, diagnostics and exit status |
| Catalogue, defaults and audition | `concert plan` and `concert audition` with omitted and explicit performance | Exact resolved events and frames, [vocal tolerances](vocal-parity.md#acceptance) |
| Singer and instrument models | Singer profiles and targets, harp and guitar reference renders | Exact compiled singer bytes and unchanged existing PCM signatures |
| Render, remix and export | `concert render`, `concert remix` and `concert export` with fixed seeds | Exact channels and frames, floating samples within 0.000001 and 16-bit output within one quantisation step |

## Full vocal plan

The [cast planner](../../crates/engine/src/performance.rs) resolves the [performed clock](../user/formats-v1.md#inspect-the-performed-clock) for native checks. It combines the lead’s written tempo changes with phrase and section stretches. Where the vocal rest is too short for an instrumental section, the clock adds only the missing quarters before the next onset. A release on that boundary stays before the insertion. A longer written rest retains its extra time. The original score coordinates stay available.

Each singer uses the shared clock and their own diction, section selection and phrasing. A held syllable keeps every assigned pitch. The [vocal plan](../../crates/engine/src/audition.rs) times the phones for each selected phrase in order. The native production planner reports both syllable and phone boundaries. The solo audition shifts the selected notes and phones together to allow for the breath, then applies the resolved expression and fitted singer. Pitch already includes transposition. The offline mix still takes prepared phrases.

[Local readings](../user/formats-v1.md#sing-two-words-together-or-two-vowels-on-one-note) apply after cast selection. Joining words combines their notes before synthesis. Replacing a glide can move a consonant to the next onset within the word. The two vowel segments share a syllable index so the gesture renderer keeps voicing continuous. For a changed reading, the planner repeats the phrase’s timing draws from a copy of the incoming random state. Later phrases retain the original stream.

## Offline playback measurements

Run `make prosody` and then `node baseline/tests/measure_editor.mjs build/production-prosody.html`. Set `CONCERT_CHROMIUM` to use a standalone browser. The script opens a fresh offline context, selects Row Home, plays the full mix twice, raises the second syllable by one dynamic step, plays it, resets the line and plays again. It then switches to another singer in the Wild Rover ensemble.

| Boundary | Elapsed time |
| --- | ---: |
| Navigation to enabled audition control on the opening page | 232 ms |
| Row Home selection to enabled mix | 33 ms |
| First full mix | 1,717 ms |
| Warm replay of the cached audio buffer | 16 ms |
| First playback after the loudness edit | 634 ms |
| First playback after reset | 616 ms |

These results came from one run on the same Linux host with headless Chromium 158.0.8127.0. Playback timings run from the button click to the first animation frame showing playback after Web Audio starts. They exclude device latency. Warm replay bypasses the engine. Editing reuses eligible plans and renders a new mix. Compilation and browser warm-up can also affect the difference between the first and subsequent renders.
