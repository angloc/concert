---
type: evidence
title: Listening verdicts
description: The owner's listening judgements on repertoire auditions, Danny Boy builds and experiments, used to calibrate feasibility thresholds and compromise costs.
---

# Listening verdicts

Historical Python commands at `a0a7c72`.

Listening verdicts supply evidence for feasibility thresholds and compromise costs. The comparisons below pair recorded judgements with the measurements that can be reconstructed.

Build and experiment labels (E1, E2, G1, G2, V1, `dbfix`, `dboh`) name renders made during the experiments.

## Danny Boy at 1.75×

- Lines 1, 2 and 7 good; lines 4, 12 and 13 unintelligible.
- Forcing the warm colour on every line (E2) did not help.
- With the model corrections (G1, G2): lines 4, 12 and 13 intelligible, with or without `keepcons`.
- The clipping on "mountain side" was fixed by `fit`.
- Line 4, default voice:
  - "bide" lacked its D until `relcoda` and `finallen`;
  - "I" sounded "Ar" until the diphthong onset rule;
  - "'tis you" had a hiss-click until `siblip` (0.5 better than 0.7) and `fricrel`;
  - "and I" sounded hurried until `td-prevocalic`;
  - "I must" sounded clipped until short diphthongs glided on (V1, judged fine).

## Danny Boy at 1.0×

- E1: lines 4, 12 and 13 good.
- Full female build with the five model corrections (`dbfix`): intelligibility fell verse by verse, and the last verse was hardly intelligible. The original female build was acceptable. Cause not yet isolated; see [open questions](../open-questions.md).
- Female singer with the fitted vowel table at source revision `e6d8b64696d774b993f49cec19b12323b6e91213`, ghost persona, lines 12–15 (score indices): the owner judged B clearest. B retains the pressure-law correction and raises only `burstgain` from 0.3 to 1.0. The V in “above” and “love” dropped out and “peace” sounded like “pee-cee” across the variants. In the full baseline mix the ghost voice was faint against the band, while the earlier balance was good.
  - To reproduce B at that revision, run `uv run --locked concert-perform` and `uv run --locked concert-fit --singer female` in a clean build, then `BIDE_LEGATO='{"burstgain":1.0}' uv run --locked concert-sing --lines 12,13,14,15 --persona --out build/i5-b.wav`.
  - Keep the ghost lines and B as listening references for I6. The accepted full mix used none of the four optional corrections. The comparison clips carry their source revision and render commands.
- In the follow-up with `burstgain` 1.0, delayed nasal preparation and suspended phonation during internal breaths, the owner heard an improvement in the V in “above” and “love”. The owner heard an abrupt transition before “until” and asked for a little more ghost vocal in the mix. The follow-up used the same female singer, fitted vowel table and ghost persona as B. Its timing left 240 ms after “peace” and its fully engaged ghost effect retained 90% of the direct vocal.
- The owner accepted the full 1.0× female performance after shortening the gap after “peace” from 240 to 160 ms and lifting the direct ghost voice by a further 0.9 dB at full effect. The render uses the I5 defaults, the middle-aged, ageing and ghost personas, and the current per-singer vowel fit. To reproduce from the revision containing this verdict, run `make package` with the default settings. The accepted `build/mix.wav` SHA-256 is `e22d706b2cb2a66c861bce2ca353e79ab82e864a1045d8c4968654d51a48e375`. The reserved passages for validation are “above me”, “love me” and “peace until” in lines 12, 14 and 15 (score indices).

## Plan measurements and listening

### Calibration on the fast lines

The original fast renders have no recorded build commands. This comparison reconstructs their plans from Git revision `6e64cee`, dividing the notated eighth-note duration by 1.75 before running its planner. It samples that revision's gesture tracks with the [current measurements](feasibility.md#plan-measurements). The early variant disables `lipcon`, `burst`, `codaasp` and `place`. The corrected variant uses that revision's defaults. Line numbers in this table follow the one-based listening notes.

| Line | Early listening | Minimum open time, early or corrected (ms) | Largest target error, early or corrected | Syllables below a consonant floor, early or corrected | Minimum open time with corrections and `keepcons` (ms) |
| --- | --- | ---: | ---: | ---: | ---: |
| 1 | Intelligible | 70 | 0.925 | 2 | 20 |
| 2 | Intelligible | 58 | 0.791 | 4 | 8 |
| 4 | Unintelligible | 70 | 0.473 | 2 | 20 |
| 7 | Intelligible | 53 | 0.891 | 4 | 15 |
| 12 | Unintelligible | 25 | 0.527 | 3 | 0 |
| 13 | Unintelligible | 54 | 1.005 | 1 | 25 |

A 50 ms floor falls between the shortest accepted early line (53 ms) and the early shortfall on “and” in line 12 (25 ms). Against early intelligibility it flags one of three failed lines, misses two and flags none of the three intelligible lines. It still flags line 12 with the model corrections, although that version was intelligible. The consonant and target probes each flag all six early lines, including all three intelligible lines. Both remain diagnostic probes. These reconstructions establish no threshold that separates acceptable from unacceptable takes.

At 1.0× (E1), the reconstructed lines 4, 12 and 13 have minimum open times of 188, 134 and 182 ms. They have no consonant-floor flags. The target probe flags only the glide in “I” on line 13 (0.414). All three recorded lines were intelligible. The fast warm-colour variant (E2) produces the same measurements as the early fast plan. The original switches and input files for the separate line 4 clips and the earlier `dbfix` full build are insufficiently recorded to pair each judgement with a measured plan.

On “moun-”, the separate `fit` comparison raises open time from 58 to 91 ms and reduces the glide error from 0.655 to 0.473. This agrees with the direction of the reported clipping repair without implying that 58 ms is always insufficient. Across the six listed lines, adding `keepcons` to the corrected plan reduces the number of syllables below a consonant floor from 16 to 1 and increases the number below 50 ms open time from 1 to 15. The listening records no improvement in intelligibility, so keep the option off by default.

### Reserved passages at normal speed

The B plan comes from `e6d8b64` with `burstgain` set to 1.0. The accepted plan comes from `cbe6132` with its defaults. Both were measured with their own gesture code and the same fitted female table, which is reproducible from the unchanged fitting inputs and algorithm. Values below are for the affected syllables. Line indices start at zero.

| Passage | Measured syllable | B open time (ms) | Accepted open time (ms) | B / accepted target error | Relevant consonant duration / floor (ms) | Listening result |
| --- | --- | ---: | ---: | --- | --- | --- |
| “above me”, line 12 | “bove” | 679 | 679 | 0.004 / 0.004 | V 78.1 / 56.0 | V dropped out in B. Articulation improved in the follow-up. |
| “love me”, line 14 | “love” | 687 | 687 | 0.016 / 0.016 | V 84.6 / 56.0 | V dropped out in B. Articulation improved in the follow-up. |
| “peace until”, line 15 | “peace” | 468 | 548 | 0.042 / 0.032 | S 121.4 / 80.5 | B sounded like “pee-cee”. The accepted take also shortened the gap before “until” from 240 to 160 ms. |

None of the three passages raises a flag in either plan. Against the audible B faults, that is three misses. Against the accepted take, it is zero false alarms. The V faults and the sound of “peace” belong with synthesis diagnostics. The gap is visible in the plan as the elapsed time from the end of the S to the beginning of “un-”, outside the within-syllable tests. The faint ghost voice is a mix fault, likewise outside their scope.

I5 records approval of the final render. It records no minimum accuracy for predicting listening verdicts. The measurements distinguish concrete kinds of timing pressure and show the direction of the `fit` correction. The fast and held-out results do not support using the flags alone to decide whether a take will sound intelligible.

### Compromise solver comparison

At normal tempo the Danny Boy solver chooses 33 adjustments, eight with a stacking premium. Vowel-target flags fall from 16 to 13 across the 172 syllables. The measurements for “above me”, “love me” and “peace until” are unchanged. These figures describe the vocal plan. The owner accepted the 13 vowel-target warnings on the I9 performance.


### Rule-driven performance at normal speed

The owner accepted the revised I16 mix at 1.0× against the pinned comparison at `2741754`. The rule demonstrations at their fitted weights were mostly subtle. The revised mix uses the full vowel in “and down”. The gradual F onset reduced the crackle in “From glen”, which remains perceptible. The owner set that residual issue aside.

The rules replace 77 of 158 comparable phrase overrides. Preflight flags the same 13 syllables as the pinned comparison. The accepted `build/mix.wav` SHA-256 is `d3d2e500805a768581c3e57ccd1dbfb613a4d49c23924ac3ec99fbd70dd28c96`.

### Voice audition diction

The owner found the first diction clips unintelligible. The revised audition used “From glen to glen” and “And I must bide” at two tempos for each voice. The owner accepted the intelligibility of the revised clips. At the clear tempo, preflight reported no unresolved findings. At the faster tempo, it reported one vowel-transition warning on “I” for each voice.

### Wild Rover verse and chorus

The owner accepted the 43.54-second verse and chorus at 130 bpm. In the [production](../../../songs/wild-rover/production.json), SPENT, MON-, WHIS-, BEER, NOW, -TURN-, GOLD and STORE mark eight consecutive downbeats. The P in “spent” releases on the downbeat. The baritone sings “I spent”, “all mi money” and “returnin’ with gold”, keeping the TH in “with”. Short guitar strokes and offbeat guitar and bodhrán attacks support the pulse, and the chorus uses a brighter, stronger vocal delivery.

The strict score check passes with 15 out-of-chord advisories, ten for fiddle and five for whistle. Vocal preflight flags nine syllables. Vowel targets account for eight flags across “wild” (three), “I” (three), “now” and “I’m”. Consonant duration is flagged on “it’s” and on one of the three occurrences of “wild”. Review the findings on the full-song arrangement before rendering it.

Build the accepted excerpt from revision [effa975](https://github.com/angloc/concert/commit/effa975e5b8f455f9a187ca900cf10675e5c3310) with `make audio PRODUCTION=songs/wild-rover/production.json`. The accepted `build/mix.wav` SHA-256 is `93318cf4f6d87c0231d095262f2cf8a977121b4e77e8f6c27f942644ed730c81`.

The owner accepted a revised chorus in a separate verse-and-chorus audition before it was carried into the four-verse arrangement. The first “no, nay, never” leaves room for the band between calls. The second “no nay” leads quickly into “never”. The singer releases the long unstressed endings in “rover” and the final “never” in about half a second.

### Wild Rover full song

The owner accepted the 173.66-second mix of all four verses and choruses at 130 bpm. The first verse uses the phrasing developed from the spoken guide, and the revised chorus follows each verse.

The strict score check passes with 60 out-of-chord advisories, with ten fiddle and five whistle notes per stanza. Vocal preflight flags 34 syllables. There are 28 vowel-target, ten consonant-duration and two vowel-duration findings, with overlap. The two duration findings are the vowels of “it’s” in the second and fourth choruses, at 25 and 43 ms respectively. These findings were present in the previous full audition.

Build this mix from revision [6303e5d](https://github.com/angloc/concert/commit/6303e5d17286c0af732cdffb9c8b51cdf3639f3f) with `make audio PRODUCTION=songs/wild-rover/production.json`. The accepted `build/mix.wav` SHA-256 is `3040024ea4c2942ef9cfc6c05c815db26101d6c375ed06948cca30f09d520d00`.

### Wild Rover stereo stage

The owner accepted the first verse and chorus with the chapel room enabled and the band gain raised by 3 dB. The audition compared room on and off at both band gains, with a fixed semicircle and matched playback loudness. The accepted 44.27-second WAV has SHA-256 `bf23498a8a5ddb20008fe72197adc8631e7cc50de332fb33d6dfbc58b5034339`.

The [production](../../../songs/wild-rover/production.json) uses the audition settings throughout the full song. The 173.66-second render measured −16.0 LUFS with a true peak of −4.56 dBTP and no clipped samples. Its `build/mix.wav` SHA-256 is `9688e5cec86cd2d60c2aa2edaf2dc2facd3bcc52471e17adb478b0244a955fb2`.

## Automatic and directed solo readings

In the [repertoire comparison](../production-parity.md#repertoire-comparison), the owner preferred automatic Liverpool and Wild Rover and heard no difference in Danny Boy. Both readings of “Row, row, home” at `2:0` sounded poor, with apparent harmonic distortion worse in the directed reading. The judgement covers the line as a whole. No individual word was singled out.

The owner heard a modest improvement with [corrected loudness](../production-parity.md#ending-edit-comparison) and chose to retain the revised Liverpool and Wild Rover readings. Danny Boy stays unchanged.

### Row Home controls

The offline editor reproduced both excerpts exactly after the listening reel’s common gain and rounding to 16-bit PCM. Peaks were −5.16 dBFS automatic and −5.55 dBFS directed. The WAV did not clip. This leaves the synthesis and playback chain open to investigation.

The [score](../../../songs/row-home/score.abc) sets E4, F4 and G4. All three nuclei use the [Irish GOAT vowel](../../../accents/irish-performance.json), a sustained OH. Only G4 lies above the [baritone’s comfortable range](../../../singers/baritone/profile.json), still inside the full range.

The table gives second harmonic power relative to the fundamental in dB. Each cell gives automatic then directed. Use the first solo line, a 240 ms Hann window centred at 0.86, 1.53 and 2.20 seconds from each 44.1 kHz preview start, and a 44,100-point Fourier transform. Sum squared magnitudes within 6% of each harmonic of 330, 349 and 392 Hz respectively. Scale those frequencies by the transposition for the lower key. Vary one input at a time.

| Input | Row | row | home |
| --- | ---: | ---: | ---: |
| Original | +3.3 / +3.8 | −1.0 / +2.0 | −1.6 / −2.5 |
| Tenor at written pitch | +2.8 / +5.5 | +4.3 / +2.8 | −1.3 / −2.1 |
| Baritone five semitones lower | +6.7 / +7.5 | +7.6 / +10.8 | +6.7 / +5.4 |
| Baritone with GOOSE replacing GOAT in the lexicon | −10.1 / −11.1 | −12.9 / −15.1 | −15.7 / −13.2 |

The balance depends strongly on vowel and register. A strong second harmonic can be part of a sung vowel. This measure alone cannot establish distortion or explain the listener’s preference.

Removing only the [plain colour](../../../songs/row-home/performance.json) kept the directed timing and changed the second “row” ratio from +2.0 to +1.4 dB. Removing only the explicit final stretch restored 36.7 ms to “home” and changed that earlier ratio to −0.4 dB. The first two syllable boundaries stayed fixed. The [voice curves](../../../crates/voice/src/curves.rs) draw seeded variation in blocks whose lengths depend on phrase duration. Compare the earlier vowels as well as the ending when judging a stretch change.

The owner heard little or no difference across six RMS-matched samples. Each reading paired the original with two separate treatments, a 10 dB cut across 585–850 Hz and a tenor at the written pitch. Measuring the first “Row” in the finished WAV confirmed that the cut reduced the second harmonic relative to the fundamental by 10 dB in both readings. Neither treatment gave a clear audible improvement. The cause of the roughness remains open.

### Tenor range and register

The owner described the tenor as weak on “Row”. The [tenor](../../../singers/tenor/profile.json) has a comfortable range of E3–C5 and a declared transition from E4 to G♯4. The written phrase falls inside that transition. The editor used for this comparison disabled the register adjustment, so it could not explain the original impression. The [current resolver](../singer-profile.md) applies the adjustment.

Use the automatic reading at `2:0`, the Irish accent, tenor, first dynamic p, mp or f and transposition −5, 0 or +5 semitones. Keep the same gain across clips. Each editor solo has 139,885 samples at 44.1 kHz. Setting `register_rd_delta` to zero in the input instead of 0.19 produced identical samples in all nine cases. Changing the base `model_defaults.rd` by 0.19 at written mp did change the samples.

| Notes | p | mp | f |
| --- | ---: | ---: | ---: |
| B3 C4 D4 | −25.89 | −24.99 | −22.70 |
| E4 F4 G4 | −26.02 | −25.16 | −22.97 |
| A4 B♭4 C5 | −24.46 | −23.63 | −21.49 |

Levels are whole-clip RMS in dB relative to unit amplitude before WAV gain. From p to f the level rose by about 3 dB in every key.

In a separate experimental build, pass the first profile transition’s bounds and delta to the existing [glottal source](../../../crates/voice/src/source.rs) in the packet’s low, high and delta fields. Set the register flag for non-zero delta. With zero delta all nine results matched the original editor samples exactly. With 0.19 the low phrase still matched at all dynamics. At mp the RMS rose by 0.12 dB at written pitch and 0.40 dB above the transition. The fraction of spectral power between 2 and 5 kHz fell by 0.58 and 2.42 dB respectively, measured over each whole clip using the one-sided Fourier transform. These changes do not establish perceived strength. The trial used no external filtering and left the singer profile intact.

### Cycle variation and phrase length

Use the [editor verification loop](../../../baseline/tests/verify_editor_engine.mjs) at `2:0` with the current singer settings. Keep the Irish accent, written key and original seed. For the tenor select both its profile and its compiled voice. Compare each reading with only `jit` and `shim` set to zero in the profile defaults. These control cycle timing and amplitude. Match whole-clip RMS for listening.

The table measures how closely the waveform repeats after one cycle. For each 40 ms frame x, take the minimum of 10 log10(sum((x−y)²) / sum(x²+y²)) over copies y starting 100–151 samples later at 44.1 kHz. Take the median at 10 ms steps around each centre, including both ends. Use ±50 ms for attacks and joins and ±100 ms for vowels. More negative values mean closer repetition. Each pair gives normal then zero variation in those two controls, in dB.

| Tenor | Attack 0.60 s | Row 0.86 s | Join 1.23 s | row 1.53 s | Join 1.92 s | home 2.20 s |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Automatic | −20.0 / −20.4 | −25.1 / −26.8 | −22.3 / −23.3 | −23.3 / −27.4 | −15.5 / −15.2 | −23.6 / −28.8 |
| Directed | −20.7 / −21.0 | −23.8 / −26.9 | −21.5 / −23.8 | −23.0 / −26.2 | −15.4 / −15.5 | −24.2 / −28.4 |

Both voices showed closer repetition on every steady vowel. The least periodic region sampled in both readings remained the join into “home”, which includes an aspirated consonant and a drop in level. Neither the metric nor a waveform difference establishes audible distortion.

Before independent variation, changing the first directed phrase’s final stretch from 1 to 1.0001 had a local effect. Both previews gained five samples and the first 76,000 samples stayed identical. At 1.001 both gained 31 samples. The first difference appeared at zero-based sample 6,396 for tenor and 6,408 for baritone, during the lead-in. See the [current ending checks](../production-parity.md#ending-edit-comparison).

The owner heard at most a very slight, possibly illusory improvement in the directed readings and could not distinguish tenor from baritone. All eight excerpts matched their intended renders after gain and quantisation. The [singer comparison](../singer-profile.md#voice-identity) separates that listening judgement from measurable differences between profiles.
