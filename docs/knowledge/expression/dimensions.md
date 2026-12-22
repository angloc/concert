---
type: evidence
title: Estimating useful controls
description: Read before acquiring recordings, fitting an articulation basis or deciding how many expressive controls to expose.
---

# Estimating useful controls

**Optimise the whole set of controls.** Both the number of dimensions and their meanings are unknown. Estimate the full range of reproducible delivery differences from human performances. Give no priority to directions represented by the current interface. Withhold the current layout, labels and parameter ranges from feature selection, rank estimation and candidate construction.

## What counts as optimal

For each plausible total dimension count, including automatic delivery alone, find the combinations that let songwriters reproduce unfamiliar target performances accurately and independently. Compare results on held-out phrases across voices and styles. Reject losses beyond the registered limits for intelligibility, naturalness and protected score events. Among the remaining designs choose the simplest whose task accuracy is within a predeclared musically negligible margin of the best, accounting for uncertainty. Record editing time, unintended changes and the trade-off between accuracy and complexity. If the sample cannot distinguish the alternatives, report a range and the missing evidence.

For example, attack and brightness might vary together. Subtracting an existing brightness control first could leave an apparent need for a separate attack control. A single combined direction might reproduce both better. Test the combined direction against independent ones without assuming either answer.

## Published dimensions

The review found several relevant reductions of singing data. None of these studies estimates the number of independently useful directions for editing the delivery of one sung syllable in a phrase.

| Study | What varied | What Concert can use |
| --- | --- | --- |
| [O’Connor, Dixon and Fazekas, 2020](https://webspace.eecs.qmul.ac.uk/s.e.dixon/pub/2020/OConnorDixonFazekas-CSMC2020.pdf) | Sixty listeners judged dissimilarity between singing techniques. Multidimensional scaling placed similar timbres near one another. | Use listener distances as an independent check. Voice, register and individual judgements matter. The paper links [materials](https://github.com/Trebolium/VoicePerception), whose current availability and reuse terms need checking. |
| [Nakano et al., 2023](https://staff.aist.go.jp/m.goto/PAPER/CMMR2023nakano.pdf) | Principal component analysis (PCA) projected pitch and timbre summaries of 102 songs onto separate two-dimensional maps. | The maps aid exploration of whole recordings. The display size supplies no estimate of within-word rank. |
| [Mehrabani and Hansen, 2013](https://www.isca-archive.org/interspeech_2013/mehrabani13b_interspeech.pdf) | Locality-preserving projections for vowel classification needed more dimensions for sung than spoken vowels. | Control vowel identity and pitch. A successful vowel classifier can mainly distinguish words the author never intended to change. |

A variance axis can mix a brighter voice, stronger attack and a shorter glide. Orthogonality in a scaled feature space does not guarantee independent perceptions, independent physical actions or useful slider names. [Jolliffe and Cadima’s review](https://doi.org/10.1098/rsta.2015.0202) describes PCA and its relation to singular value decomposition (SVD).

## Recordings and rights

The [matched singing pilot](pilot.md) records the usable subsets, rights audit and results. The table below describes published inventories. Public access alone establishes no public-domain status. Check the specific release and intended use before each further study.

| Material | Usable comparison | Limitation and access |
| --- | --- | --- |
| [GTSinger paper, table 2 and appendix](https://arxiv.org/html/2409.13832v1), [corpus](https://github.com/AaronZ345/GTSinger) and [format](https://github.com/AaronZ345/GTSinger/blob/main/docs/data-format.md) | First choice for timing. Natural and technique takes share lyrics, key and rhythm. Scores and word, phone and technique labels support matching. The three English singers contributed 4.76, 3.47 and 4.90 hours, totalling 13.13 hours across conditions. | These hours include both sides of comparisons. The six techniques include breathiness, vibrato and glissando. They do not label local word emphasis or short versus sustained /aʊnd/. Three singers permit sensitivity checks only. [Dataset terms](https://github.com/AaronZ345/GTSinger/blob/main/dataset_license.md) list CC BY-NC-SA 4.0 and additional indemnity and authority terms. Use is on hold. |
| [VocalSet paper, section 3](https://archives.ismir.net/ismir2018/paper/000114.pdf), [record](https://zenodo.org/records/1442513) | First choice for effort. Across 20 singers and 10.1 hours, look for compatible piano and forte scales or arpeggios at the same tempo, pitch and vowel. | Exercise labels are coarse and do not guarantee matched individual notes or calibrated recording levels. Limited connected text. Verify the exact audio release and terms separately from the paper before use. |
| [Livingstone and Russo, RAVDESS](https://journals.plos.org/plosone/article?id=10.1371/journal.pone.0196391), [record](https://doi.org/10.5281/zenodo.1188976) | External check across 23 singing actors, two English statements, repetitions and normal versus strong emotional intensity within each non-neutral emotion. Compare within actor and statement. | Emotional intensity differs from local emphasis. Recordings underwent pitch correction and actor-level peak normalisation. Two texts cannot establish lexical transfer. The paper reports CC BY-NC-SA 4.0 for the database. Verify the chosen release. |

Keep each corpus separate initially. Use independent evidence for timing and effort. Never fill in missing lyrics or phone boundaries from an unrelated singer to construct a joint observation. Cross-check the same features on compatible material. Catalogue licences for recordings, annotations, ratings and permitted derived outputs separately. Record source version, checksums, exclusions, consent restrictions, attribution and any retention limits. Keep restricted media, intermediate measurements and fitted values out of builds and commits pending rights review. If use is unclear, document the gap and use cleared material. The deferred [singer profile work](../../decisions/0020-measurable-singer-profiles.md) concerns individual identity and can remain separate.

## Estimation protocol

The [phrase pilot](pilot.md) implements a limited version. Local estimation is not yet built. Register the target contrasts, exclusions, feature groups, splits, listening criteria and uncertainty rules before inspecting results.

1. **Count usable pairs first.** Tabulate independent singers, songs, repeated takes, common pitches, vowel types, boundary classes and tempi per contrast. Audit label offsets against audio, including closures and rests. Flag processing, accompaniment and uncertain transitions. Check /nd/ before a fricative versus a vowel separately. If an effect is confounded with singer or text, report it as unidentifiable. A large frame count cannot repair missing contrasts.
2. **Define one row per matched sung occurrence and contrast.** Align by score, word, sung assignment and neighbouring phones. Keep takes from the same phrase together. Subtract the reference features from the directed take in a consistent direction. Retain contrast means separately. Centring removes a uniform response, so inspect the mean and an uncentred decomposition alongside centred PCA. Replicate differences estimate measurement noise. Avoid counting reversed pairs or shared controls as independent evidence.
3. **Measure trajectories and boundaries.** Include attack rise and decay, local level relative to the phrase, harmonic balance and spectral tilt, pitch residual in cents, vibrato when sustained, vowel movement onset and width, nasal and stop timing, gap and next onset. Record durations in milliseconds and beat fractions for interpretation. Avoid including redundant sums and their parts as independent variables. Measure glide features only where present. Mark unreliable high-pitch formant estimates as missing. Retain timing before resampling contours so alignment cannot erase the effect sought.
4. **Separate context and scale.** Split by singer and song before fitting anything. Reserve unfamiliar words and a separate corpus where possible. In training only, adjust for remaining register, vowel, tempo, phrase position and recording differences. Preserve the directed contrast. Scale columns by reliable training spread with a repeatability floor. Balance groups so dozens of spectral bins cannot outweigh one duration by construction. Compare alternative scales, group weights and analyses with level removed. Analyse context-specific feature sets separately where needed.
5. **Estimate rank.** For the centred, scaled matrix X compute the thin SVD X = UΣVᵀ. Columns of V describe feature combinations, UΣ scores occurrences. Report squared singular values as fractions of their sum, loadings with units restored, held-out reconstruction error and the error for important low-variance cues such as stop release. Compare against repeat noise and a shuffled contrast null that respects the pairing and grouping. Retain all expressive variation, including level, timing and movement already editable today. Never project out the current controls. Compare several ranks and alternative rotations at each rank. SVD minimises squared reconstruction error for the chosen linear representation. Songwriter task performance determines the final choice.
6. **Check stability and feasibility.** Resample whole singers and songs, show leave-one-singer-out results and disclose weak coverage. Align signs consistently. Near-tied directions may rotate, so compare the retained subspaces and test interpretable rotations within them. Freeze the candidate bases before checking which the synthesiser can realise. Record any missing synthesis capability separately from the estimated human dimensions. Check the realised audio for monotonic change, distinguishability, saturation and side effects. A principal component is an observation, never a direct command to the synthesiser.

## Interpreting possible outcomes

| Observed result | Editorial consequence to test |
| --- | --- |
| A reliable effort direction combines attack, harmonic balance and level. | Test one coordinated direction against separate directions. Check whether independent level adjustment belongs in mixing. |
| Vowel and coda changes follow the available time once the next onset is fixed. | Compare automatic redistribution with direct control over duration and internal timing. |
| At the same endpoints listeners consistently hear connected versus detached delivery, independent of effort and vowel movement. | Compare an automatic contextual choice against one named connection control. Expose the latter only if authors need that independent choice. |
| A direction changes sign with singer or disappears on unfamiliar words. | Investigate conditioning or confounding. Withhold a global control. |

## Listen before choosing controls

Use the [case comparisons](evidence.md) in complete phrases first. Counterbalance order and hide labels from listeners and test operators. Include identical pairs with a “same” option as a separate reliability check. For discrimination use randomised ABX trials where X matches A or B. For direction ask which rendition sounds more emphatic or ends earlier. Collect word identification, naturalness and intended meaning separately. Use isolated sounds only to diagnose failures. Borrow blinding and hidden references from [ITU-R BS.1116-3](https://www.itu.int/dms_pubrec/itu-r/rec/bs/R-REC-BS.1116-3-201502-I%21%21PDF-E.pdf) without claiming a standard impairment test measures expression.

After freezing candidates, include the current interface and gain-only or timing-only alternatives as comparators under the same playback conditions. Include a separate level-matched timbre comparison. Use dry and mixed renders, unfamiliar words, accents and singers. Predefine the smallest useful improvement, tolerable intelligibility and naturalness losses, sample size and stopping rule. Estimate uncertainty across listeners and items, with chance at one half for balanced two-choice trials. Hold back the final test set until the choice is fixed.

Counterbalance interface order and give equal practice time. Set tasks by example recordings and musical outcomes, without naming current controls. Measure target matching, ability to change one perceived property while preserving another, completion time and errors. Count independent continuous choices across all panels, including gestures and hidden controls. Report automatic rules, categorical decisions and exact score constraints separately. Compare candidates at equal control counts as well as across ranks. Test combinations because individually weak directions can interact. Apply the [selection criterion](#what-counts-as-optimal) on validation data and confirm once on the untouched test set.

If coverage fails, record only missing contrasts with consenting singers. Cross ordinary, light and strong focus with connected and detached delivery, varying one instruction at a time and including combinations to test interactions. Repeat the same words, pitch and tempo within each singer. Include /nd/ before /f/ and a vowel, simple vowels and new words. Keep microphone gain fixed. Determine further recording needs from repeat variability and the agreed precision goal.
