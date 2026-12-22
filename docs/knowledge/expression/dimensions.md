---
type: evidence
title: Estimating useful controls
description: Read before acquiring recordings, fitting an articulation basis or deciding how many expressive controls to expose.
---

# Estimating useful controls

**A pilot is feasible. The number of useful sliders is unknown.** Start with existing emphasis, release and vowel controls as the baseline. Estimate which differences in human delivery recur when singer, text and melody are held constant. Then ask what remains audible and useful after the existing controls have done their job. A successful result could mean improving the response of an existing control and adding none.

## Published dimensions

The review found several relevant reductions of singing data. None of these studies estimates the number of independently useful directions for editing the delivery of one sung syllable in a phrase.

| Study | What varied | What Concert can use |
| --- | --- | --- |
| [O’Connor, Dixon and Fazekas, 2020](https://webspace.eecs.qmul.ac.uk/s.e.dixon/pub/2020/OConnorDixonFazekas-CSMC2020.pdf) | Sixty listeners judged dissimilarity between singing techniques. Multidimensional scaling placed similar timbres near one another. | Use listener distances as an independent check. Voice, register and individual judgements matter. The paper links [materials](https://github.com/Trebolium/VoicePerception), whose current availability and reuse terms need checking. |
| [Nakano et al., 2023](https://staff.aist.go.jp/m.goto/PAPER/CMMR2023nakano.pdf) | Principal component analysis (PCA) projected pitch and timbre summaries of 102 songs onto separate two-dimensional maps. | The maps aid exploration of whole recordings. The display size supplies no estimate of within-word rank. |
| [Mehrabani and Hansen, 2013](https://www.isca-archive.org/interspeech_2013/mehrabani13b_interspeech.pdf) | Locality-preserving projections for vowel classification needed more dimensions for sung than spoken vowels. | Control vowel identity and pitch. A successful vowel classifier can mainly distinguish words the author never intended to change. |

A variance axis can mix a brighter voice, stronger attack and a shorter glide. Orthogonality in a scaled feature space does not guarantee independent perceptions, independent physical actions or useful slider names. [Jolliffe and Cadima’s review](https://doi.org/10.1098/rsta.2015.0202) describes PCA and its relation to singular value decomposition (SVD).

## Recordings and rights

These are public research leads. Public access alone establishes no public-domain status. The assessment uses published inventories and documentation. Actual matching counts, audio quality and permission for the intended outputs remain unverified.

| Material | Usable comparison | Limitation and access |
| --- | --- | --- |
| [GTSinger paper, table 2 and appendix](https://arxiv.org/html/2409.13832v1), [corpus](https://github.com/AaronZ345/GTSinger) and [format](https://github.com/AaronZ345/GTSinger/blob/main/docs/data-format.md) | First choice for timing. Natural and technique takes share lyrics, key and rhythm. Scores and word, phone and technique labels support matching. The three English singers contributed 4.76, 3.47 and 4.90 hours, totalling 13.13 hours across conditions. | These hours include both sides of comparisons. The six techniques include breathiness, vibrato and glissando. They do not label local word emphasis or short versus sustained /aʊnd/. Three singers permit sensitivity checks only. [Dataset terms](https://github.com/AaronZ345/GTSinger/blob/main/dataset_license.md) specify CC BY-NC-SA 4.0. |
| [VocalSet paper, section 3](https://archives.ismir.net/ismir2018/paper/000114.pdf), [record](https://zenodo.org/records/1442513) | First choice for effort. Across 20 singers and 10.1 hours, look for compatible piano and forte scales or arpeggios at the same tempo, pitch and vowel. | Exercise labels are coarse and do not guarantee matched individual notes or calibrated recording levels. Limited connected text. Verify the exact audio release and terms separately from the paper before use. |
| [Livingstone and Russo, RAVDESS](https://journals.plos.org/plosone/article?id=10.1371/journal.pone.0196391), [record](https://doi.org/10.5281/zenodo.1188976) | External check across 23 singing actors, two English statements, repetitions and normal versus strong emotional intensity within each non-neutral emotion. Compare within actor and statement. | Emotional intensity differs from local emphasis. Recordings underwent pitch correction and actor-level peak normalisation. Two texts cannot establish lexical transfer. The paper reports CC BY-NC-SA 4.0 for the database. Verify the chosen release. |

Keep each corpus separate initially. Use independent evidence for timing and effort. Never fill in missing lyrics or phone boundaries from an unrelated singer to construct a joint observation. Cross-check the same features on compatible material. Catalogue licences for recordings, annotations, ratings and permitted derived outputs separately. Record source version, checksums, exclusions, consent restrictions, attribution and any retention limits. Keep restricted media, intermediate measurements and fitted values out of builds and commits pending rights review. If use is unclear, document the gap and use cleared material. The deferred [singer profile work](../../decisions/0020-measurable-singer-profiles.md) concerns individual identity and can remain separate.

## Estimation protocol

Proposed analysis, not yet built. Register the target contrasts, exclusions, feature groups, splits, listening criteria and uncertainty rules before inspecting results.

1. **Count usable pairs first.** Tabulate independent singers, songs, repeated takes, common pitches, vowel types, boundary classes and tempi per contrast. Audit label offsets against audio, including closures and rests. Flag processing, accompaniment and uncertain transitions. Check /nd/ before a fricative versus a vowel separately. If an effect is confounded with singer or text, report it as unidentifiable. A large frame count cannot repair missing contrasts.
2. **Define one row per matched sung occurrence and contrast.** Align by score, word, sung assignment and neighbouring phones. Keep takes from the same phrase together. Subtract the reference features from the directed take in a consistent direction. Retain contrast means separately. Centring removes a uniform response, so inspect the mean and an uncentred decomposition alongside centred PCA. Replicate differences estimate measurement noise. Avoid counting reversed pairs or shared controls as independent evidence.
3. **Measure trajectories and boundaries.** Include attack rise and decay, local level relative to the phrase, harmonic balance and spectral tilt, pitch residual in cents, vibrato when sustained, vowel movement onset and width, nasal and stop timing, gap and next onset. Record durations in milliseconds and beat fractions for interpretation. Avoid including redundant sums and their parts as independent variables. Measure glide features only where present. Mark unreliable high-pitch formant estimates as missing. Retain timing before resampling contours so alignment cannot erase the effect sought.
4. **Separate context and scale.** Split by singer and song before fitting anything. Reserve unfamiliar words and a separate corpus where possible. In training only, adjust for remaining register, vowel, tempo, phrase position and recording differences. Preserve the directed contrast. Scale columns by reliable training spread with a repeatability floor. Balance groups so dozens of spectral bins cannot outweigh one duration by construction. Compare alternative scales, group weights and analyses with level removed. Analyse context-specific feature sets separately where needed.
5. **Estimate rank.** For the centred, scaled matrix X compute the thin SVD X = UΣVᵀ. Columns of V describe feature combinations, UΣ scores occurrences. Report squared singular values as fractions of their sum, loadings with units restored, held-out reconstruction error and the error for important low-variance cues such as stop release. Compare against repeat noise and a shuffled contrast null that respects the pairing and grouping. Repeat after accounting for the changes achievable with existing controls. This second estimate addresses additional controls.
6. **Check stability and feasibility.** Resample whole singers and songs, show leave-one-singer-out results and disclose weak coverage. Align signs consistently. Near-tied directions may rotate, so compare the retained subspaces and test interpretable rotations within them. Try a constrained combination of existing engine parameters to reproduce each candidate. Check the realised audio for monotonic change, distinguishability, saturation and side effects. A principal component is an observation, never a direct command to the synthesiser.

## Interpreting possible outcomes

| Observed result | Editorial consequence to test |
| --- | --- |
| A reliable effort direction combines attack, harmonic balance and level. | Recalibrate **Expressive emphasis**. Keep **Gain** for a level-only change. |
| Vowel and coda changes follow the available time once the next onset is fixed. | Derive them from the existing release handle. A second duration slider would duplicate it. |
| At the same endpoints listeners consistently hear connected versus detached delivery, independent of effort and vowel movement. | Compare an automatic contextual choice against one named connection control. Expose the latter only if authors need that independent choice. |
| A direction changes sign with singer or disappears on unfamiliar words. | Investigate conditioning or confounding. Withhold a global control. |

## Listen before choosing controls

Use the [case comparisons](evidence.md) in complete phrases first. Counterbalance order and hide labels from listeners and test operators. Include identical pairs with a “same” option as a separate reliability check. For discrimination use randomised ABX trials where X matches A or B. For direction ask which rendition sounds more emphatic or ends earlier. Collect word identification, naturalness and intended meaning separately. Use isolated sounds only to diagnose failures. Borrow blinding and hidden references from [ITU-R BS.1116-3](https://www.itu.int/dms_pubrec/itu-r/rec/bs/R-REC-BS.1116-3-201502-I%21%21PDF-E.pdf) without claiming a standard impairment test measures expression.

Compare the existing system, gain-only or timing-only baselines and candidates of increasing rank at fixed playback gain. Include a separate level-matched timbre comparison. Use dry and mixed renders, unfamiliar words, accents and singers. Predefine the smallest useful improvement, tolerable intelligibility and naturalness losses, sample size and stopping rule. Estimate uncertainty across listeners and items, with chance at one half for balanced two-choice trials. Hold back the final test set until the choice is fixed.

Choose the smallest stable set that meets the perceptual criteria and whose next direction adds no practically useful improvement. Check that songwriters can predict each control's effect, change one without losing another and reproduce a target reading. Prefer an existing control or an automatic contextual rule where either suffices. Preserve explicit timing and lexical distinctions even if they explain little variance. Inconclusive evidence warrants no new slider.

If coverage fails, record only missing contrasts with consenting singers. Cross ordinary, light and strong focus with connected and detached delivery, varying one instruction at a time and including combinations to test interactions. Repeat the same words, pitch and tempo within each singer. Include /nd/ before /f/ and a vowel, simple vowels and new words. Keep microphone gain fixed. Determine further recording needs from repeat variability and the agreed precision goal.
