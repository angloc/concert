---
type: evidence
title: Production audition measurements
description: Timings and parity checks for the Row Home editor-to-audition workflow and full renders.
---

# Production audition measurements

Historical Python commands at `a0a7c72`.

The initial I28 acceptance runs used Debian 13 x86-64, CPython 3.13.5 and an AMD EPYC 9V74 with nine logical CPUs visible. Row Home cast a baritone and harp for a 10-second render. The cold run fitted a new shape table. The warm run reused that table with its input record. Both synthesised all audio.

| Full Row Home render stage | Cold fit | Warm fit |
| --- | ---: | ---: |
| Validation, shapes and voice planning | 168.88 s | 0.17 s |
| Lead synthesis | 2.84 s | 3.36 s |
| Instrumental synthesis | 11.12 s | 12.83 s |
| Mix and save | 7.95 s | 8.87 s |
| Total | 190.78 s | 25.23 s |

The Chromium acceptance run opened a portable score, moved the second “row” from quarter-note beat 1 to 1.25 and raised it from `mf` to `f`. Playback began **5.53 seconds** after the edit, including JSON export, validation and rendering with a warm shape cache. The audition command took **3.96 seconds**, including 2.63 seconds of vocal synthesis. The 3.06-second excerpt reused the harp stem byte for byte and the edited plan had no unresolved vocal shortfalls. The unedited lead, harp stem, mix and cue timeline matched I27 with identical fitted shapes.

## Full release productions

The coverage-instrumented acceptance build refitted one lead singer per production on the same workspace. Times exclude release encoding.

| Full render stage | Wild Rover, 173.66 s, four instrumentalists | Danny Boy, 152.35 s, seven instrumentalists |
| --- | ---: | ---: |
| Validation, shapes and voice planning | 209.68 s | 212.53 s |
| Lead synthesis | 81.93 s | 77.99 s |
| Instrumental synthesis | 98.01 s | 232.27 s |
| Mix and save | 150.11 s | 119.23 s |
| Total | 539.73 s | 642.02 s |

The local I28 package's Danny Boy HTML and Wild Rover FLAC matched the local I27 package byte for byte. The editor HTML added the selected line's audition command. See the [operator procedure](../../user/README.md#plan-and-audition-a-line).

## I32d.3 editor audio comparison

The five Wild Rover previews in the [editor PCM fixture](../../../benchmarks/fixtures/editor-pcm.json) differed from I32c with unchanged frame counts. The I32d.2 parent and I32d.3 gave identical samples for all fixture entries. In a separate control build, allowing stressed monosyllables to qualify for weak forms again restored every I32c signature. The lexicon marks *for* and *it's* as stressed in Wild Rover. The updated fixture retains that stress.

In Liverpool, the two alternatives for each of bars 7 and 19 matched the four experimental renders byte for byte after the final /d/ release was limited to the boundary before /f/. These comparisons check reproduction of the experiments. The choice of melody and syllable assignment remains open.

## Authored Row Home

The [native recording](../../user/formats-v1.md#native-recording) ran from the production file outside the checkout with an empty environment. The written structure test checks cue times. To limit CI cost, the existing source test records a single beat with both performers hard left and the room off. It checks the silent right channel, the manifest, three PCM files and protection of an existing take.

For a local comparison, capture the two unedited Float32 channels from the editor verification worker before playback. Multiply by 32767 and compare with the signed PCM16 master. Across 441,000 frames per channel the largest absolute difference was 0.988 of one PCM step, including dither. The short editor signatures stayed unchanged. The prepared Python reference matched the harp samples exactly. Its earlier vocal reading and master differed from the current editor.

A repeat produced identical samples. Disabling the room and then moving the singer to −45° and harp to 25° changed the master each time and preserved both stems. Removing cues and comparing omitted performance with a version-only file gave identical audio at 444,234 frames. Transposition by one semitone changed both stems and the master.

## Plucked strings

The [source test](../../../crates/cli/tests/check.rs) reuses one sung beat for the harp and both guitars. The steel-string reference uses two half-beat C major strums at mp, with the second reversed and damped. The first strum spans a tie. Both strokes share the 31,017-frame automatic clock. To reproduce the comparison, use Python `do_guitar` with pitches 60, 64, 67 then 67, 64, 60, velocity 0.42, onset spacing 0.018 seconds and seed 517 plus the note index. Subtract the rank delay from the half-beat duration after damping. Write stereo PCM16 at gain 0.34 with dither seed 1. Both channels matched the native stem sample for sample locally. CI checks points across both attacks and decays within one PCM step.

The [worker check](../../../baseline/tests/verify_editor_engine.mjs) uses the existing straight-tempo pass to compare guitar in Wasm and native Rust. The largest Float32 sample difference was below 0.000000002. The directed harp signatures and the dry Row Home harp samples stayed unchanged.

## Harp directions and profiles

The same beat checks a rolled C chord. For a Python `do_harp` reference, take the player settings from the source test. Draw timing and velocity variations in pitch order 60, 64, 48 with roll ranks 1, 2, 0. Delay the bass by a quarter of the stretched beat plus 20 ms and apply its fixed velocity after the draw. Write stereo PCM16 at gain 0.30. Both channels matched locally across all 31,017 frames. The test samples eight points with the same tolerance as guitar.

The default Row Home voice, harp and master WAVs matched the earlier render byte for byte, including when the older request omitted pluck, register and body. Changing only the first mode’s left gain to 2 or only the decay at MIDI 63 to 0.5 seconds changed the harp and mix while preserving the vocal. The editor PCM signatures stayed unchanged.

## Plucked ensemble

The [source test](../../../crates/cli/tests/check.rs) adds one ensemble take to the same beat. Steel and nylon share the tied guitar strokes, with a harp on a separate bass line. The same take includes a fiddle section and solo cello on distinct parts with identical notes. The right channel must carry sound. The test checks the manifest, frame count and channels for every take. An invalid resonance in a later player must fail before the directory is created.

A local four-performer check also assigned all three instruments to the same part. Repeating the wet render and replacing an absent performance with a version-only file reproduced the same master and stems. Removing the room and moving the last right-hand player hard left changed only the master and silenced its right channel. Transposing up a semitone changed every stem. The original Row Home voice, harp and master matched their earlier WAVs byte for byte.

## Bowed strings

The [one-beat test](../../../crates/cli/tests/check.rs) gives fiddle and cello two plucks, a slurred downstroke and an upstroke. It compares both stems across the changes and samples the cello against Python within one PCM step. No extra take is needed. The [planner test](../../../crates/engine/tests/audition.rs) rejects an arco chord, invalid body scale and zero register width before synthesis.

For the local reference, use the [native controls](../../../crates/engine/src/production/plucked/bowed.rs) at 441 Hz with seed 1000 and the Python `bow_string` and `bow_light` functions. Add `harp.pluck` forces at 0.32 gain for MIDI 64 and 65, velocity 0.42, seeds 1000 and 1001, each lasting one eighth of the stretched beat. Pass the sum through `bowed.radiate` with the cello preset and seed 50. Write centred stereo PCM16 at gain 0.30. All 31,017 left samples matched locally. This isolates synthesis under equal controls. The Python phrase planner also varies individual onset and release times.

The [body tables](../../../crates/engine/model/bowed.json) come from the [model generator](https://github.com/angloc/concert/blob/a0a7c72dcdaa319f21e4c60430808b305547c2a3/benchmarks/editor_engine_constants.py). Changing cello scale to 0.7 changed both passages. Changing only friction preserved the opening plucks. Restoring cello after switching profiles restored the stem exactly. The unseated version-only and automatic performances matched.

## Bowed sections

The same take gives the [fiddle section](../../user/formats-v1.md#bowed-strings) two musicians for the plucks, one for the slur and three for the upstroke. The mean absolute left–right difference in the three test windows was 42.56, 0.23 and 142.77 PCM steps. A [timing test](../../../crates/engine/src/production/player.rs) checks that opposite shifts preserve the order of fast notes, keep a slur connected and leave a written gap intact. The planner rejects a zero count, negative gain and a phrase starting on a rest.

Locally, repeating seed 17 reproduced the stem exactly. Seed 22 changed it. Changing the last phrase to four musicians at gain 0.7 preserved the first 21,000 frames. Explicit and implicit solo settings matched. In a ten-second cello mix with two players plucking and three bowing, the peak absolute difference between native and Wasm was below 3.8 × 10⁻⁹. These checks establish reproducibility and separation. Perceived realism still needs listening.

## Cast overrides

The [mixer](../../../crates/production/src/lib.rs) places the lead using the vocal packet offset and shifts each instrumental track before quantisation. The [meter](../../../crates/production/src/dynamics.rs) targets active audio across all channels. An explicit lead target also replaces the automatic −18 LUFS setting in balance.

The existing ensemble test compares the lead 882 frames late and the nylon guitarist 1,764 frames early with their original waveforms at 44.1 kHz. In local comparisons the lead and eight instrumental tracks each measured within 0.003 LU of −28 LUFS. Editing one changed only that dry file and the master. The unedited take matched its previous bytes.

With [variation](../../user/formats-v1.md#seeded-variation), repeated takes matched byte for byte. Changing each of 11 seeds in turn changed only that track and the master. The choir test checks Python’s pitch and timing draws.

## Section selection

The [cast planner](../../../crates/engine/src/performance.rs) resolves named selectors on the performed clock. Adjacent phrases matching one mood or verse form a single span including intervening rests. Explicit anchors distinguish a phrase release from the next onset. Overlapping spans merge before the backing loudness measurement.

The lead keeps the full tempo map when sitting out. Each singer uses their own phrases. The [players](../../../crates/engine/src/production/player.rs) select attacks after start overrides and before strum delays or lay-back. Both endpoints use the same picosecond rounding as attack times. The end is exclusive. Releases, resonance and the room continue.

The [ensemble test](../../../crates/cli/tests/check.rs) retains the active reference tracks alongside a silent singer and guitarist. In a local four-bar take at 90 bpm the lead sang the verse, one guitar played throughout, and the other seven instrumentalists and two backing singers joined for the chorus. The attack at 4/3 seconds survived rounding, the harp rang into the rest, and repeating the selection with overlapping names left every file byte-identical.

## Backing singers

The [native recorder](../../../crates/cli/src/check/render.rs) reuses each backing singer’s checked pitches, diction and phrase timings on the lead clock. The [engine](../../../crates/engine/src/production.rs) applies the fitted voice and expression once. Each dry backing track goes through the existing accompaniment balance, seating and room path. The lead keeps its mono recording and foreground processing.

The [ensemble test](../../../crates/cli/tests/check.rs) puts two tenors alongside a baritone on the same written note. A 210 ms syllable delay and 20 ms cast offset put the answer at 230 ms. Breathing can precede the note. The test compares early and sustained energy, checks seats and preserves the unedited steel guitar.

A local repeat produced identical bytes for the master and all 12 dry files (three singers, eight instrumental roles and footfalls). The backing tracks measured within 0.01 LU of −23 and −21 LUFS. Changing one backing profile, phrasing, offset or level changed just that file and the master. Moving the singer with or without room reflections changed only the master. Removing both backing singers restored the previous single-singer recording byte for byte.

## Segment continuity

The [native mixer](../../../crates/production/src/lib.rs) places dry PCM in blocks of 705,536 frames at 44,100 Hz. The [gain plan](../../../crates/production/src/dynamics.rs) covers the whole take. Each block inherits the previous gain and filter state. Early reflections overlap the next block. A single [room feedback network](../../../crates/room/src/lib.rs) reuses its send buffers, then the mixer masters the recording once. The [harp](../../../crates/instruments/src/lib.rs) keeps its own 15-second blocks with up to five seconds of overlapping resonance. The performance clock sets the end of all tracks.

The [existing mix test](../../../crates/engine/tests/audition.rs) stretches one interlude to put a footfall and ringing harp across the join. It checks both channels against a continuous reference around frame 705,536. The clock test plans a 22-second tied whistle and drone without another audio render.

Local comparisons used a continuous build with only the duration limits lifted. The 17-second take and a take ending one frame into the second block matched it exactly as stereo Float32. Native and Wasm differed by less than 2 × 10⁻⁹. For a 33-second take with a singer, sustained pipes and whistle, harp, drum and steps, all dry WAVs and the master matched the continuous build byte for byte with the room both on and off.

A four-minute take with one vocal phrase, a tied pipe chord, steps and room produced 10,584,000 frames per track. Peak resident memory was 516,556 KiB on Linux. Dry files, the vocal gain analysis, room sends and the master still require memory proportional to duration. Keep the longer comparisons outside routine CI.

## Footfalls

The [one-beat ensemble](../../../crates/cli/tests/check.rs) checks both channels against Python’s `do_other`. A heel starts 12 ms before the recording and its toe overlaps the tail of the heel. The next step has a fractional beat, a positive offset and greater weight. The [planner](../../../crates/engine/src/production/footfalls.rs) resolves these once per performance. The [renderer](../../../crates/instruments/src/footfalls.rs) uses the [shared ground modes and filters](../../../shared/band/footfalls.json), seed 900 plus the list index and alternating stereo gains. Local effects keep double precision until the mixer records the stem.

Local comparisons matched Python exactly over 31,017 stereo frames for the ensemble, a guitar take with silent and out-of-range steps and a pipe take with a shared stem. The ensemble repeated exactly. Removing the steps restored the original master and all player stems. Switching on the room changed the master and preserved the dry effects. A ten-second vocal and guitar mix with four steps repeated exactly and matched between native and Wasm across 441,000 frames.

## Reed pipes

The [one-beat test](../../../crates/cli/tests/check.rs) ties an unsorted chord across its pressure peak and follows it with a fresh chord at the written dynamic. The first written pitch selects the override. The [planner](../../../crates/engine/src/production/player/pipes.rs) sorts pitches for the profile, then samples pressure every 10 ms. The [renderer](../../../crates/instruments/src/pipes.rs) rotates the harmonics continuously, updates each reed’s drift every 50 ms and delays the right channel by 330 frames. Python and Rust share the [bore and filter data](../../../shared/band/pipes.json).

Local comparisons with Python matched both channels at all 31,017 frames for the four-reed profile, a two-reed variant and a two-semitone transposition. The variant changed the sound and repeated exactly. Switching back restored the original stem. One held chord matched the tied chord. Changing the first seed preserved the second drone after the delayed tail. A zero peak silenced the first drone. Invalid pitch indices and unordered or negative pressure points failed before rendering.

The [two-bar example](../../user/formats-v1.md#reed-pipes) matched the original Python renderer over 124,068 stereo frames. Enabling the room changed the master and preserved the dry stem. The ten-second vocal and drone mix differed by less than 1.5 × 10⁻⁸ between native and Wasm over 441,000 frames.

## Low whistle

The [one-beat ensemble](../../../crates/cli/tests/check.rs) compares a slide, a slurred cut, a rest and a new breath with Python’s `do_whistle` within one PCM step. The [planner](../../../crates/engine/src/production/player/whistle.rs) starts controls 250 ms before each phrase and continues 200 ms after it. The [pipe](../../../crates/instruments/src/whistle.rs) excites eight harmonics and five pitch-following resonators using the same [model data](../../../shared/band/whistle.json) as Python.

Locally both stereo channels matched Python at every one of 31,017 frames with the supplied profile, a second profile tuned 22 cents higher and the original transposed up two semitones. The second profile changed the sound and repeated exactly. Restoring the original recovered the first stem. A tied pair matched one held note, a rest stayed silent and removing either the cut or sustained vibrato changed the corresponding take.

A ten-second vocal and whistle mix differed by less than 3 × 10⁻¹¹ between native and Wasm over 441,000 frames. The [four-beat example](../../user/formats-v1.md#low-whistle) and its tongued and delayed variants matched the original Python player exactly. Delaying the last note by 25 ms left the first 50,000 frames unchanged before dither. The WAV differed there by at most one step on the right because dither processes the left channel first and skips digital silence.

## Frame drum

The [one-beat ensemble](../../../crates/cli/tests/check.rs) includes a [bodhrán](../../user/formats-v1.md#frame-drum) 10 ms behind the beat. The accented hit rings across a tie. The second hit comes three quarters of the way through the beat and the damping hand shortens its tail. The test checks silence between strokes and after the second decay, and compares samples with [Python](https://github.com/angloc/concert/blob/a0a7c72dcdaa319f21e4c60430808b305547c2a3/src/concert/band/bodhran.py) within one PCM step. Both hosts use the same [drumhead modes and tipper filters](../../../shared/band/bodhran.json).

Locally, all 31,017 stereo frames matched Python exactly at 135 and 175 Hz. Switching profiles changed the sound, repeating the second profile reproduced it and restoring the first recovered the original samples. Transposing by two semitones preserved the drum. Four overlapping hits with a 10 ms lead also matched Python, including the cropped first stroke. The planner rejects pitched notes and zero resonance. A ten-second vocal mix with six drum hits matched exactly across native and Wasm hosts at float32 precision (441,000 frames).

## Guitar profile switching

The source test switches steel, nylon, nylon and steel on tied and damped strokes. Repeats restore the WAVs and manifest. Zero resonance quality reports `body.modes[0]` before creating the take.

The one-beat ensemble also passed local switches by resource name for harp, guitar, cello, whistle, pipes and bodhrán. Only the selected WAV and master changed. Repeats and restores were exact. Invalid profiles named the field. With room enabled and no seats, omitted and version-only performances matched byte for byte.

Left-channel squared difference energy divided by signal energy was 0.00346 for nylon and 0.00658 for steel, below the 80% ratio limit. RMS levels differed by 0.51 dB on the strokes and 0.57 dB on Row Home. These measures establish tonal difference only.
