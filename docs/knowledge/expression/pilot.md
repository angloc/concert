---
type: evidence
title: Matched singing pilot
description: Read before selecting controls to see which variations predict another take and why the corpus cannot determine local articulation rank.
---

# Matched singing pilot

**One recurring combination warrants further study. The optimal number of controls remains unknown.** In these recordings a change of level often accompanied a change of spectral balance. The first direction reduced prediction error on another take by 15.49% relative to predicting the training mean alone. The best point estimate used one direction. The comparisons cannot establish that it beats two or three. No existing Concert parameter, slider, synthetic voice or song was used to construct the features or select ranks.

This is a test of repeatable variation in **whole sung phrases under emotional direction**. It measures neither the listener's ability to hear a change nor the songwriter's ability to make it. A direction carries no instruction to boost particular frequencies in Concert.

## Material and limits

| Source | Audit and decision |
| --- | --- |
| [Livingstone and Russo, RAVDESS](https://doi.org/10.1371/journal.pone.0196391) | [Song audio](https://doi.org/10.5281/zenodo.1188976), [mirror snapshot](https://github.com/bagustris/ravdess_song/tree/5399a0268792063d96c6e80da8d2212bd231af2b/archive). Inventory of 1,012 distinct song files across 23 actors, with actor 18 absent. Excluded 92 neutral takes without a strong condition. All 920 selected mono 48 kHz 16-bit files passed the format, distinct file hash, non-silence, full-scale sample and pitch coverage checks. |
| [VocalSet, Wilkins et al.](https://doi.org/10.5281/zenodo.1442513) | Direct archive access was unavailable here. The [attributed CC BY 4.0 subset](https://github.com/mblackman/vocalset-vowel-voicebanks/tree/c48ab544e94e9788fec11be52b365026bb4a017c/source) contains 100 sustained straight tones. The [classifier example](https://github.com/Trebolium/VocalTechClass/tree/815c017cf2fb04eb5cd31de6fb85e47682911684/example_ds) contains spectrograms without piano and forte pairs. Neither qualifies for the independent effort check. This finding concerns the subsets only. |
| [GTSinger, Zhang et al.](https://arxiv.org/abs/2409.13832) | [Demo](https://github.com/AaronZ345/GTSingerDemo/tree/8dd5a7dbf70884744b34783e06bcbfb5e929d517) lacks the required English alignments. [Mirror](https://github.com/liangsw20/GTSinger/tree/dc6c01fc093514f1e8137f98437328118c937128) contains English timing metadata and Git LFS audio pointers. Stopped at inventory and format inspection. The [additional terms](https://github.com/AaronZ345/GTSinger/blob/main/dataset_license.md) include indemnification referring to M4Singer and an employer-authority declaration. No authority to agree was assumed. No measurements entered the analysis. |

RAVDESS credit goes to Steven R. Livingstone and Frank A. Russo (2018). The [paper](https://journals.plos.org/plosone/article?id=10.1371/journal.pone.0196391) describes the database under [CC BY-NC-SA 4.0](https://creativecommons.org/licenses/by-nc-sa/4.0/). This non-commercial research computed new aggregate statistics from recordings. No audio, individual measurements, actor profiles or reusable synthesis weights are distributed. Apply the same terms to any adapted database material. Review rights separately before any use in a product. The authors peak-normalised by actor and adjusted pitch. Neither absolute vocal pressure nor natural tuning can be recovered here.

## Design and replication

The [pre-analysis protocol](../../../benchmarks/expression/protocol.md) was written before waveform analysis, following inventory inspection. It is an internal plan, without external registration. The later paired rank intervals below are exploratory. The [measurement code](../../../benchmarks/expression/measure.py) pairs strong minus normal within actor, text, emotion and repetition. There are 460 pairs and two repeats per row, giving 230 rows from 23 independent actors. The two seven-syllable texts share an ending. Each uses six 300 ms notes followed by 600 ms. Calm and happy use major, sad, angry and fearful use minor. There are no annotated /nd/ boundary contrasts, measured local glide durations or word-specific focus instructions. No timing labels were inferred from the waveform.

For each of 92 folds, withhold one actor, one text and one mode. Fit only on the remaining actors singing the other text and mode (44 or 66 rows). This changes emotion group too. The [analysis](../../../benchmarks/expression/study.py) predicts one repeat from the other in both directions. It uses training means and scales throughout. Rank zero predicts the training mean. Full rank copies the observed contrast. All candidates use the same test rows. Generalisation beyond these two closely related melodies remains untested.

The table reports the percentage reduction in total squared error in scaled feature space. Negative values mean worse prediction. Intervals resample whole actors 2,000 times with the folds fixed. They omit uncertainty from retraining and do not correct for searching ranks. Overlap compares the full and leave-one-actor-out subspaces, which share most of their training material. Full-rank overlap is one by construction.

| Rank | Singular value | Centred variance % | Error reduction % | 95% interval | Overlap |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 16.437 | 29.50 | 15.49 | 9.83 to 23.06 | .998 |
| 2 | 12.599 | 17.33 | 13.25 | 0.74 to 25.31 | .997 |
| 3 | 10.863 | 12.88 | 13.68 | −1.73 to 28.30 | .996 |
| 4 | 9.899 | 10.70 | 11.07 | −5.29 to 27.07 | .998 |
| 5 | 8.342 | 7.60 | 8.87 | −9.85 to 26.44 | .996 |
| 6 | 7.493 | 6.13 | 4.36 | −19.10 to 25.89 | .998 |
| 7 | 5.968 | 3.89 | 3.07 | −21.18 to 25.51 | .982 |
| 8 | 5.807 | 3.68 | 0.39 | −27.10 to 25.43 | .991 |
| 9 | 5.431 | 3.22 | −0.50 | −27.64 to 24.56 | .996 |
| 10 | 5.168 | 2.92 | −2.23 | −29.45 to 23.60 | .999 |
| 11 | 4.453 | 2.16 | −2.17 | −30.48 to 24.92 | 1.000 |

Ranks one and two pass the primary improvement, lower-bound and stability screens. Two falls 2.24 points behind one, just outside the planned two-point margin. Three is within the margin but fails the lower-bound check. Paired 95% intervals for rank one’s advantage are −5.14 to 10.66 points over two and −8.28 to 12.60 over three. **Keep the first direction as a replication candidate. Do not infer a unique rank.**

## What moved together

These are descriptive movements in original units over the whole sample. Mean is strong minus normal. Noise is the RMS half-difference between replicate contrasts. The scale includes feature-group balancing. PC columns show one standard deviation along that direction about the mean, with sign fixed by the largest absolute loading. A negative span on PC1 does not mean singing strongly shortened the average phrase.

| Quantity | Mean | Noise | Scale | PC1 | PC2 |
| --- | ---: | ---: | ---: | ---: | ---: |
| Active span, ms | 31.89 | 254.98 | 725.42 | −171.47 | 149.37 |
| Time to loud region, ms | 62.91 | 222.65 | 426.65 | −2.12 | 83.37 |
| Time from loud region, ms | 60.67 | 335.99 | 760.55 | −106.85 | 74.05 |
| Active RMS, dB | 3.61 | 1.23 | 5.68 | 3.46 | −0.52 |
| Level spread, dB | 0.78 | 1.66 | 3.46 | 0.48 | 1.81 |
| 1–2 kHz balance, dB | 1.22 | 1.21 | 4.27 | 1.92 | −0.64 |
| 2–4 kHz balance, dB | 2.17 | 1.31 | 5.46 | 2.52 | −0.55 |
| 4–8 kHz balance, dB | 0.52 | 1.36 | 4.39 | 0.69 | −0.26 |
| Median pitch, cents | 27.37 | 51.50 | 112.90 | 24.65 | 37.82 |
| Pitch interquartile range, cents | 70.53 | 148.82 | 364.25 | 53.51 | 148.47 |
| Periodicity | −.043 | .022 | .084 | −.038 | −.007 |

Band levels are relative to 0.1–1 kHz. The mean active level change had a 95% actor interval of 2.87 to 4.52 dB. The 2–4 kHz ratio changed by 1.70 to 2.66 dB on the same interval convention. The span interval crossed zero (−29 to 96 ms). Timing estimates are sensitive to quiet tails, breaths and the relative threshold. Pitch uses integer-lag autocorrelation with a periodicity gate and may contain octave errors. Interpret neither pitch nor periodicity as direct measures of vocal effort.

## Sensitivity and decision

- Including the mean gave the first uncentred direction 43.33% of squared magnitude. After centring, the first direction explained 29.50% of variance. In a block sign check none of 2,000 random flips reached the observed repeat agreement about zero (one-sided Monte Carlo p approximately .0005). That test includes the mean response and does not establish rank.
- Equal feature weights gave a rank-one improvement of 13.94% (8.50 to 21.48). Omitting both level features and refitting gave 7.99% (2.02 to 15.14). The remaining features can still correlate with level. A 25 dB activity threshold gave 22.90% (16.33 to 29.84). Rank one led the nested ranks in all four analyses, but the magnitude is sensitive to segmentation.
- Allowing one coordinate per observation from the first two axes gave 9.73% improvement, versus 13.07% after rotating them by 45 degrees. The ordering reversed at 25 dB (19.42% versus 15.01%). The choice of coordinate uses only the input take. Using both axes gives identical reconstruction under either rotation. These results give no reliable preference for slider orientation.
- Freeze the comparison of the first direction, the first two together and their rotated pair as research alternatives. Replicate with independently directed, matched singing before testing synthesis. **Stop at phrase evidence.** The two texts cannot identify gesture timing, effects of a following consonant, or an optimum for the complete interface. Do not replace an editor control, calibrate a singer or change a reference recording from these numbers.

## Reproduction

Use the locked project environment and a cleared copy of the [mirror](https://github.com/bagustris/ravdess_song/tree/5399a0268792063d96c6e80da8d2212bd231af2b). Its Git tree for `archive` is `d68d4ffaaee1724f1d445777474eaa225d2d65a4`. Set the input to the directory containing the actor folders.

```sh
make expression-study RAVDESS=/path/to/archive
```

The target runs [synthetic checks](../../../benchmarks/expression/test_study.py) and the four analyses without network access to a corpus. The SHA-256 of concatenated binary SHA-256 digests in actor, text, emotion, repeat and intensity order is `44a88d82a06ab00ab0b21382f75d54fc2be9c8fab48e5e4fde7d3ac271f236e5`. The script checks it before reporting estimates. SciPy can warn about skipping a non-audio WAV chunk. No waveform or per-actor output is required in the repository. Retain only the aggregate report here.
