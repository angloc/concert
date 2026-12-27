---
type: evidence
title: Recording sources and listening calibration
description: Read before acquiring recordings, interpreting the independent dynamics check or substituting an audio model for a listener.
---

# Recording sources and listening calibration

**Test a change of tone at matched playback level.** Forte had a higher median spectral centroid than piano for every singer retained in a secondary analysis. This suggests a candidate acoustic cue. It leaves open how listeners hear emphasis, whether connection varies independently and how many controls authors need. Keep the [choice of dimensions](dimensions.md) open.

## Which recordings can answer which question?

[Dai et al.](https://www.cs.cmu.edu/~rbd/papers/singstyle2023.pdf) report 372 minutes of English singing. The 80 same-singer, multiple-style songs are across languages. The [published route](https://www.shuqid.net/singstyle111) redirected to a missing GitHub Pages site. The [poster](https://www.cs.cmu.edu/~music/shuqid/poster_25_Dai.pdf) gives an author contact. Research access is advertised. No grant or usable download was verified.

Request the English recording identifiers, paired takes, phoneme and phrase boundaries, score and performance MIDI. Clarify independent access, local analysis, listening panels, external model processing, aggregate publication and use in software separately. Start with an inventory. Match actual words and notes, flag improvisations and changes of register, key or pulse, and count independent singers and songs. Style labels bundle changes. They cannot identify the effect of a single instruction.

[Wilkins et al., VocalSet](https://zenodo.org/records/1442513) provide a 2.1 GB archive (VocalSet11.zip, deposit checksum 0c09396242f946e7111ad7d8fc649b81). The three organisations in the larger release must not be counted as independent takes. The complete audio download timed out. [Faghih and Timoney](https://www.mdpi.com/2076-3417/12/18/9257) describe 3,560 files, including missing or extra notes in individual performances. [Donaher's corrected edition](https://zenodo.org/records/10200775) is a separate release. Verify its correspondence by recording before mixing annotations.

## Independent dynamics check

We used only the two derived CSV tables in the [pinned secondary study](https://github.com/Eimy-san/vocalset-validity/tree/01af8d8e02bd9c27fb0fb17fe76da2f2faaf61a0/data). They joined one to one on 2,688 distinct filenames. Sixteen singers have both straight and vibrato versions of the English “Row, Row, Row Your Boat” excerpt. Those are potential connected-word examples with a different contrast from the dynamics exercises. The complete recordings and individual alignments remain unchecked.

For scales and arpeggios require identical filenames except for forte versus piano, including singer, key, tempo category and vowel. Accept the shared spelling error in arpeggios on both sides. Keep fast and slow separate because articulation can differ too. Screen for equal positive sound counts, median fundamental frequencies within one semitone and duration ratio at most 1.10 in either direction. After finding 146 inventory entries with duration discrepancies over 100 ms between tables, also exclude pairs with either discrepancy. This exploratory screen cannot ensure identical notes or timing.

| Comparison | Pairs | Singers with positive median / included | Median shift in spectral centroid, Hz | 95% bootstrap interval, Hz |
| --- | ---: | ---: | ---: | ---: |
| All filename pairs | 429 | 19 / 19 | +332 | +290 to +395 |
| Screened | 246 | 18 / 18 | +328 | +270 to +429 |
| Screened fast | 176 | 18 / 18 | +282 | +236 to +362 |
| Screened slow | 70 | 16 / 16 | +404 | +327 to +570 |

Subtract the piano value from forte within each pair. Take each singer's median and then the median across singers. Resample singers 10,000 times with replacement, seed 32, taking percentile limits. The intervals describe singer variation within this sample. They exclude systematic extraction errors. The tempo groups differ in membership.

The [extractor](https://github.com/Eimy-san/vocalset-validity/blob/01af8d8e02bd9c27fb0fb17fe76da2f2faaf61a0/code/extract_spectral_fast.py) divides by peak amplitude and subsamples to 16 kHz without explicit anti-alias filtering. Its RMS cannot recover recorded level. The centroid measures where spectral magnitude is concentrated, in Hz. A higher value is consistent with brighter sound. Aliasing, pitch, consonants and silence may affect it. Recompute on the original waveforms at native rate, check clipping and note correspondence, and compare steady vowels separately from attacks. Compare level-only, timbre-only and combined changes in blind phrases. Do not apply a fixed 328 Hz shift to synthesis.

Run `make effort-study VOCALSET_TABLES=/path/to/data` with unmodified data_manifest.csv and spectral_features.csv from the linked revision. The [analysis](../../../benchmarks/expression/effort.py) checks both file digests and prints aggregates. It reads no other corpus. Keep files outside the repository and routine CI.

## Assemble a public-domain sample

Start with the [Library of Congress National Jukebox bulk metadata](https://data.labs.loc.gov/jukebox/) for 5,882 items. Prefer the supplied CSV to crawling web players. The Library describes a US public-domain assumption based on dates. Check [item rights](https://www.loc.gov/collections/national-jukebox/about-this-collection/rights-and-access/) and [UK duration rules](https://www.gov.uk/government/publications/copyright-notice-duration-of-copyright-term/copyright-notice-duration-of-copyright-term) separately. Record evidence for publication, recording, performance, composition, lyrics, arrangement and transfer, territory and permitted uses. Separate openly licensed material from public domain. Quarantine uncertainty before fetching audio. Check bulk access terms and third-party processing separately.

1. Filter English solo vocals, preserve catalogue identifiers and normalise title and singer aliases. Group by work, vocalist, matrix and take. Verify different takes with audio fingerprints. Reissues and alternate transfers belong together.
2. Prioritise repeated lines across verses and distinct takes by one singer. Use different singers for transfer tests. [Schumann-Heink’s 1917 Danny Boy](https://www.loc.gov/item/jukebox-189331/) is matrix C-16502, take 3, with orchestra. That number alone establishes neither access to takes 1 and 2 nor clean voice isolation.
3. Retrieve only cleared candidates. Preserve checksums and source metadata. Mark noise, speed drift, accompaniment and separation artefacts. Align repeated text and notes, then blind-check vowel onset, movement, closure, release and following attack with two annotators. Retain uncertain boundaries. Reject masked events for acoustic estimates.
4. Publish the funnel from catalogue rows to usable matched lines with exclusions and independent singer and work counts. Split before fitting, keeping related transfers together and testing new singers and works. Use this material for coverage and transfer. Fill missing independent contrasts with the [controlled recording design](words.md).

No bulk sample was verified or ingested. Report zero confirmed matches as unknown yield until the catalogue has been screened.

## Can a model stand in for a listener?

Use an audio-capable model initially to flag cases for review. [Modrzejewski and Radzikowski](https://arxiv.org/abs/2610.13247) found substantial presentation-order effects in tested music judges. [SongEval](https://arxiv.org/abs/2505.10793) offers a separate human breathing and phrasing criterion at song level. Neither validates local English word emphasis.

1. Reanalyse [Livingstone and Russo, S1 Table](https://doi.org/10.1371/journal.pone.0196391.s004). Join by stimulus ID to the [pilot](pilot.md), audio-only song, expecting 920 unique files and 460 strong/normal pairs matched on actor, text, emotion and repetition. Resolve missing rows before scoring. Use differences in human mean intensity as the target. Report how often the instruction agrees with listeners, including ties. Genuineness is a separate outcome. Aggregate means cannot reconstruct individual listener agreement.
2. Freeze model version, decoding, prompt variants, tie rule and calibration procedure on development singers. Use opaque identifiers and audio with no filenames, instructions to the singer or scores. Ask which sounds more intense, allowing equal or uncertain. Swap order in independent sessions. Repeat with identical clips, no audio, substituted audio, paraphrases and level matching. Track reversals, false distinctions, abstentions and coverage. Do not submit restricted audio to a service without clearance.
3. On held-out actors and the other text compare direction accuracy, rank correlation with human differences and prediction error against chance, level alone and a simple acoustic baseline. Resample actors, keep repeats together and report each text separately. Compare gain-matched stimuli to fresh human ratings where processing changes the stimulus. Never treat repeated model calls as independent people.
4. Require a second blind comparison on unpublished Concert phrases including both Liverpool contexts, Danny Boy and unseen material. Ask about focus, connection, intelligibility and naturalness separately. Estimate human agreement using split panels. Before testing, set acceptable error relative to that agreement and minimum useful coverage. Require improvement over simple baselines with uncertainty and stable order controls for each task. Failures stay with human listeners. Keep songwriter usability and release decisions human.

This is a calibration protocol. No model or human listening scores were generated here. Recognition of a published clip cannot establish generalisation to new renders.
