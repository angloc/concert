---
type: evidence
title: Word timing and delivery
description: Read before using English word annotations or transferring a phrase contrast to individual words. Covers licences, matched counts and the limits of the local estimates.
---

# Word timing and delivery

**The available evidence supports a word timing audit. It does not identify an optimal set of articulation controls.** One source has word times in finished mixes. Another has repeated solo performances under different emotional instructions. Neither varies just one word while keeping its neighbours fixed. Do not pool them as though they measured the same event.

## What the English labels tell us

[JamendoLyrics](https://huggingface.co/datasets/jamendolyrics/jamendolyrics) provides word and line times. We used the [archived snapshot](https://github.com/f90/jamendolyrics/tree/f093b7a74e034deac21eb5ea3fc40769b29c35b0) by Durand, Stoller and Ewert. Its [licence](https://github.com/f90/jamendolyrics/blob/f093b7a74e034deac21eb5ea3fc40769b29c35b0/LICENSE) excludes audio and lyrics from the software's MIT grant. We used the [per-track metadata](https://github.com/f90/jamendolyrics/blob/f093b7a74e034deac21eb5ea3fc40769b29c35b0/JamendoLyrics.csv) for non-commercial research, excluded all 13 English tracks marked ND and kept the seven below. Verify the licence version at source before any reuse. This report contains aggregate timing measurements only.

| Recording and attribution | CC label | Words | Matched lines after screening |
| --- | --- | ---: | ---: |
| [Embers, Avercage](https://www.jamendo.com/track/1465148/embers) | BY-NC-SA | 189 | 5 |
| [One Way Street, The.Madpix.Project](https://www.jamendo.com/track/1530532/one-way-street) | BY-NC-SA | 183 | 3 |
| [Crowdpleaser, Jason Miller](https://www.jamendo.com/track/1144143/crowd-pleaser) | BY-NC-SA | 521 | 1 |
| [Is It Right?, Lower Loveday](https://www.jamendo.com/track/1559614/is-it-right) | BY-SA | 212 | 4 |
| [Bad Side, Rxbyn](https://www.jamendo.com/track/1556580/bad-side) | BY | 440 | 14 |
| [Vision, LUNABLIND](https://www.jamendo.com/track/1492699/vision-radio-edit) | BY-NC | 288 | 6 |
| [Feel (Stripped), Cortez](https://www.jamendo.com/track/1481500/feel-stripped) | BY | 355 | 4 |

All 2,188 words matched a timing row. The 347 lines passed order, duration and line-end checks. Of 1,841 internal boundaries, 1,527 (82.9%) shared an endpoint to within 1 ms, 311 had a positive gap beyond that tolerance and three overlapped. Shared labels may reflect real connected singing or the annotation convention. They cannot tell us when a consonant closed or voicing ceased. Of 38 spellings ending in **nd** inside lines, 17 preceded a vowel letter and none preceded **f**. Spelling is only a screen. There is no matched “bound for” versus “bound once” comparison.

We counted 54 distinct repeated lines of at least three words. Comparing the first two occurrences, 46 matched in duration within 10%. Nine had a mix-envelope correlation of at least .95 allowing 100 ms of shift. We excluded those as possible copies. This conservative screen can reject similar independent takes or miss copied vocals under a changed backing. Across the remaining 37 line pairs the median absolute displacement of 220 internal word starts was 1.67% of line length and the 90th percentile was 5.33%. These are differences between renditions and annotations combined. They are not annotation error rates. Without separate vocal tracks, matched pitch and explicit direction, none qualifies for a causal comparison of vocal effort.

## What predicted a repeat

The [protocol](../../../benchmarks/expression/local-protocol.md) used the same 920 non-neutral [Livingstone and Russo RAVDESS recordings](pilot.md#material-and-limits) as the phrase study, under the same research conditions and attribution. This is a different analysis of the same sample. It cannot independently replicate the original finding.

We measured 260 ms at the start and 450 ms at the end of sustained activity. The two opening words differ across the two texts. Both end in “door”. These windows approximate regions of the first and last notes. **No claim of verified word boundaries is made.** Neither an independent listening audit nor a manual phone alignment was available. The [published automatic alignments](https://github.com/FotiniKrp/Interpretable_Singing_Emotion_Recognition/tree/aa929f2133944f9986c71dc1a2cf0936823eebdc) refer to preprocessed recordings. We found no explicit licence covering those results and used no third-party times.

- The median detected span was 2.52 s. The 10th and 90th percentiles were 2.14 and 3.16 s. In 366 of 920 recordings the span differed from the written 2.4 s by over 300 ms. Breath, late release, annotation uncertainty and performance timing are confounded.
- Requiring usable pitch and complete windows at all three placements retained 206 of 230 actor, text and emotion combinations, seven to ten per actor across all 23 actors. Each had two strong and two normal takes. Of 412 paired contrasts, median pitch differed by more than a semitone in 81 opening and 25 closing pairs. Dropping entire combinations with any such difference left 136 across all 23 actors. This screen includes pitch estimation errors.
- The local SVD used all eleven measured features, replacing phrase timing with energy onset, central width and centroid. It had no predefined direction. Each training fold excluded the test actor, text and melodic mode as in the [phrase study](pilot.md#design-and-replication). The opening word was unseen in training. The final word was shared. The mode change also changes the emotion group. There are no independent held-out songs with corresponding directions.

Error reduction is relative to predicting the training mean. Intervals are descriptive 95% actor bootstrap intervals with fixed folds. Negative results mean worse prediction. The difference row subtracts the change at the start from the change at the end within each matched pair.

| Local target | PC1 variance | Rank one improvement and interval | Rank two improvement and interval | Rank one minus two interval, points |
| --- | ---: | ---: | ---: | ---: |
| Opening | 25.21% | 1.79% (−4.12 to 7.99) | 1.88% (−4.18 to 8.91) | −2.80 to 2.94 |
| Ending | 34.51% | 0.62% (−5.00 to 9.85) | −1.74% (−9.83 to 9.99) | −1.06 to 5.55 |
| Difference | 27.65% | −8.16% (−13.33 to −3.36) | −11.51% (−19.20 to −4.15) | −1.60 to 7.51 |

The mean level rose by 3.52 dB at the opening and 3.57 dB at the ending. That common response coexisted with weak prediction of variation around the mean. Even a stable first axis (leave-one-actor-out overlap .997, .991 and .989 respectively) need not predict another rendition. No nested rank from one to eleven met the primary 5% improvement threshold.

## Checks on interpretation

| Rank one sensitivity | Opening | Ending | Difference |
| --- | ---: | ---: | ---: |
| 40 ms earlier | −2.69% | 0.18% | −7.54% |
| 40 ms later | 3.23% | −0.49% | −8.59% |
| Pitch screen | 3.69% | 4.01% | −1.08% |
| Equal feature weights | 0.38% | −0.25% | −7.30% |
| Omit level features | −1.45% | −2.15% | −6.68% |

Selecting the larger coordinate of two per input take gave 2.28% at the opening and −1.01% at the ending. Rotating the pair by 45 degrees gave 0.26% and −1.80%. Using both axes is invariant to rotation. Transferring a single axis from the other position gave −1.64% at the opening and 0.09% at the ending. These tests offer no defensible slider orientation.

Separately, we refitted the original phrase analysis on the full original training folds, restricted its directions to the eight shared non-timing features and orthonormalised them in order. In this space the first phrase direction improved prediction by 3.34% at the opening (0.01 to 8.85) and 3.63% at the ending (0.16 to 10.93). Two directions gave 2.99% and −9.17%. Selecting one of the first two gave 4.12% and −7.11%, or 3.84% and −6.68% after rotation. The baseline here uses the phrase mean and scale. These percentages do not compare directly with the eleven-feature local fits.

**Stop decision.** The measurements do not identify which combinations of effort, connection, glide timing and closure a songwriter needs. Failure to find repeatable local variation under a phrase-wide instruction is compatible with quite strong effects under word-specific instructions. Leave the control count open. No synthesis or interface change follows.

## Alternative sources and missing contrasts

| Source | Opportunity and limit |
| --- | --- |
| [Children’s Song Dataset](https://github.com/equal-singer/CSD) | 50 English songs in two keys from one singer. CC BY-NC-SA 4.0 with a stated restriction against defaming the singer. MIDI supports syllable timing. The phoneme strings have no phone boundaries. Key changes prevent a fixed-pitch replication. |
| [SingStyle111, Dai et al.](https://www.cs.cmu.edu/~rbd/papers/singstyle2023.pdf) | Strong candidate for connected singing. Across languages, 80 of 111 songs have multiple styles by the same singer, with phoneme alignments. The [Zenodo item](https://doi.org/10.5281/zenodo.10265401) distributes the paper. We could not confirm recording access and reuse terms from the [project page](https://www.shuqid.net/singstyle111). The paper's licence cannot establish rights to recordings. |
| [Huang and Benetos, MUSDB18 word annotations](https://doi.org/10.5281/zenodo.15547046) | Manually adjusted times for 45 English songs. [Audio and vocal stems](https://sigsep.github.io/datasets/musdb.html) require academic access approval. No matched local instructions. |
| [Hannover vocal modes](https://www.tnt.uni-hannover.de/tnt/en/dataset-vocal-mode) | CC BY-NC 4.0, four singers and 3,752 sustained productions. Multiple microphones capture the same production. Mode labels do not isolate stronger effort at otherwise identical phonation. |
| [VocalSet](pilot.md#material-and-limits) | The [secondary analysis](access.md) found matched piano and forte measurements. Verification on original recordings remains open. [NHSS](https://hltnus.github.io/NHSSDatabase/uploads/NUSLicence-GLC-Bidisha.pdf) requires a signed research agreement. GTSinger remains excluded. |

The smallest missing design crosses two levels of local focus with two levels of connection in the same singer, notes, text and tempo. Randomise instructions and repeat each condition independently. Contrast the same /nd/ ending before /f/ and a vowel. Include simple vowels, other words and different melodies. Annotate onset, vowel movement, nasal, closure, audible release and next attack separately. Have a second listener check alignment and pitch blind to condition. Keep disagreement and unidentifiable events explicit. Obtain informed recording and analysis consent first. No singer was contacted or recorded.

## Reproduction

Use the [pinned RAVDESS material](pilot.md#reproduction) and archived JamendoLyrics checkout above with the locked project environment. The [audit](../../../benchmarks/expression/boundaries.py) checks the selected inventory digest and uses the packaged FFmpeg executable to measure mixed envelopes. The [local study](../../../benchmarks/expression/local.py) checks the original audio digest and prints aggregate spectra, movements, coverage and prediction results. The [checks](../../../benchmarks/expression/test_study.py) use synthetic signals. The command neither downloads nor publishes recordings.

```sh
make word-study RAVDESS=/path/to/archive JAMENDO=/path/to/jamendolyrics
```
