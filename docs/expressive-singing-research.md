# Singer Identity and Musical Expression

**Deferred.** [Decision 0041](decisions/0041-independent-expression-research.md) keeps this programme independent of [product delivery](../PROJECT_PLAN.md). The [specification](i33-specification.md#singer-identity-and-musical-expression) describes what authors should be able to retain when changing singer or interpretation.

One study can ask two questions. Can listeners recognise an individual across performances? What is the smallest set of musical choices that lets an author reproduce an intended delivery across singers and unfamiliar material? Their interaction matters. A singer may respond to effort with a distinctive change in brightness even when two singers sound similar at rest.

## What prompted the study

In consecutive comparisons the listener could distinguish the Danny Boy renditions more readily than Liverpool. “Oh” exposes a sustained vowel. In “bound for” and “bound once more”, the vowel, nasal, closure and following sound divide a limited interval differently. Test whether the intended word stands out while “once more” retains its timing. Distinguish focus from lexical stress, level, duration and connection. A single listening report motivates this comparison but cannot establish population preferences.

## What the evidence supports

| Investigation | Finding | Limit on interpretation |
| --- | --- | --- |
| [Literature and implementation](knowledge/expression/evidence.md) | Effort can change spectral balance as well as level. Perceived timing depends on the sounds around a boundary. | Published dimensions address different tasks. None of the reviewed studies establishes Concert’s control count. |
| [RAVDESS phrase pilot](knowledge/expression/pilot.md) | 920 non-neutral takes from 23 singing actors gave 460 strong versus normal pairs. The first direction reduced repeat prediction error by 15.49% against the training mean. | Two texts and emotional instructions. The evidence could not separate one direction from two or three. |
| [Local repeat tests](knowledge/expression/words.md) | Rank one improved opening prediction by 1.79% and ending prediction by 0.62%. Both intervals included zero. No rank from one to eleven passed the 5% local threshold. | The windows approximate notes. A repeatable phrase effect cannot be assigned to a word from these data. |
| [JamendoLyrics audit](knowledge/expression/words.md) | Seven tracks supplied 2,188 words. Of 1,841 internal boundaries, 1,527 shared endpoints within 1 ms. Screening 54 repeated lines left 37 candidate pairs. | No matching /nd/ before /f/ contrast was established. Shared labels cannot locate closure and release independently. |
| [VocalSet secondary analysis](knowledge/expression/access.md) | Two tables joined on 2,688 names. Of 429 piano and forte pairs, 246 survived screening. All 18 retained singers had positive median shifts in spectral centroid. The median across singers was +328 Hz, with a 95% singer bootstrap interval of +270 to +429 Hz. | Peak normalisation removes original level information. Subsampling may introduce aliasing. The result suggests a brightness comparison at matched level. It supplies no synthesis constant or listener judgement. |
| [Concert voice comparisons](knowledge/singer-profile.md#voice-identity) | The listener found singers hard to distinguish on the same note. Harmonic balance matched 60 of 64 held-out takes. Broad spectral bands matched all 64. | The two measures test repeatability on a single exercise. No human recognition rate was measured. |

The raw VocalSet download timed out. The published description covers 3,560 files. The larger release organises material three ways, so repeated files must be deduplicated. The analysed tables included 16 singers with both straight and vibrato readings of “Row, Row, Row Your Boat”. Those may help investigate connected words, but the instruction differs from piano versus forte. No full-waveform replication, archive yield or model calibration result is available.

## Independent work plan

On resumption, first reanalyse the existing VocalSet and RAVDESS evidence. Inventory usable repetitions and estimate how much variation each design can separate. Keep the corpora separate. A change of emotion or text cannot stand in for a repeat. Report missing contrasts and uncertainty before collecting more data.

R1–R3 can proceed concurrently. R4–R6 can use suitable subsets as they become available. Share one recording inventory, annotation scheme, measurement pipeline, listening interface and set of analysis protocols. Record source and annotation revisions, permissions, exclusions, grouping, seeds and reproduction commands once per experiment. Stop an inconclusive comparison without holding up other work.

### R1. Inventory and access

Index each take by singer and voice classification, material, pitch and register, interpretation and repetition. Seek several singers per class and repeated readings at fixed notes, text and effort. Mark which recordings support comparisons within a singer, between singers and across directions.

* **SingStyle111.** Dai and colleagues report 372 English minutes and 80 songs with multiple styles by the same singer across all languages. The published project link redirected to a missing site. The Zenodo entry supplies the paper. The poster gives an author contact. Confirm access and terms for local measurement, listening panels, external processing, aggregate publication and software use separately. Obtain a paired English inventory with phrase and phoneme alignments, scores and performance MIDI. Count comparable notes and words after excluding improvisation and incompatible takes. No access grant is assumed.
* **Public-domain collection.** Start with the Library of Congress bulk catalogue of 5,882 National Jukebox records. Use the CSV before fetching audio. Preserve source IDs, publication evidence, territory, permissions, attribution, checksums and exclusions. Check recording, performance, music, text, arrangement and transfer separately. The catalogue records a US public-domain assumption. Resolve UK use and provider terms before acquisition. Keep openly licensed material in a separate category.
* **Matching.** Find English solo performances, repeated verses and distinct takes. Normalise work and performer names, retain matrix and take numbers and fingerprint audio to group reissues. Schumann-Heink’s 1917 Danny Boy is matrix C-16502, take 3, with orchestra. The number alone gives no evidence that two other takes are available. Check masking, noise, speed drift and separation artefacts before retaining events.
* **Output.** Report the counts from source rows through cleared recordings to usable pairs by singer, work and boundary. Distinguish unexamined sources from a measured zero. Use uncontrolled comparisons to assess coverage and transfer. Reserve causal claims for controlled contrasts.

### R2. Establish human baselines and calibrate listening models

Use the same blind interface for cleared human recordings and synthetic controls. Include brief familiarisation, randomised presentation, hidden identical clips and independent takes. Compare different singers on the same material and the same singer on new material. Report false matches and false distinctions separately, within and across classifications. Compare unfamiliar and familiarised listeners. Keep identity, classification, perceived direction, intelligibility, naturalness and preference as separate judgements. Measure listener agreement before relying on automatic screening.

For automated evaluation, start with intensity because the pilot already contains the same recordings. SongEval supplies a separate comparison for breathing and phrasing across whole songs. A music-judging study by Modrzejewski and Radzikowski reported order bias, so score both orders separately. Neither study validates local focus.

Use the human intensity ratings in RAVDESS S1 Table. Verify audio-only song IDs against the expected 920 files. Compare human differences within 460 pairs with the original instructions before scoring any model. Keep genuineness separate. Aggregate means cannot recover individual agreement.

Freeze model revision, prompt, decoding, tie and abstention rules on development singers. Blind filenames and instructions. Apply the panel controls above, reverse pair order, remove or substitute audio and paraphrase questions. Score direction, rank agreement, error, reversals, false distinctions and coverage against chance, level and a simple acoustic model. Hold out actors and text, keep repetitions together and resample actors. Use new ratings for level-matched transformations.

Validate again on unpublished Concert lines with separate questions about emphasis, connection, intelligibility and naturalness. Set minimum coverage and tolerable error relative to human split-panel agreement before testing. Accept a model for screening only on tasks where it beats simple alternatives and passes the controls. Retain human review for disputed readings, songwriter usability and release decisions. Never upload audio without clearance.

### R3. Replicate and fill the gaps

Verify the original VocalSet archive and annotation revision. Compare pitch, note count and timing by ear, measure at native sample rate and check clipping. Separate attacks from sustained vowels. Compare level alone, timbre alone and their combination. Report differences by singer and tempo with uncertainty.

If R1 leaves gaps, obtain informed consent for repeated takes crossing focus and connection at fixed text, tempo and notes. Randomise directions and keep microphone gain fixed. Include /nd/ before /f/ and a vowel, simple vowels and unfamiliar melodies. Have two independent annotators mark attack, vowel movement, nasal, closure, audible release and next onset blind to direction. Preserve disagreement and missing events. Size further collection from repeat variability and target precision.

### R4. Estimate singer and interpretation effects

Cross singer, musical material, register and interpretation with independent repetitions. Where coverage permits, use a hierarchical model with partial pooling to estimate differences between singers, common effects of direction, singer-specific responses to direction and register, interpretation by musical context, and residual repeat variation. Separate annotation uncertainty where repeated labels permit it. Report confounded effects as unresolved. Check whether observed differences exceed variation between takes by the same singer.

Measure matched differences across timing, pitch, spectral shape, energy and articulation. Estimate noise from repeats. Fit scaling and singular value decomposition on training data alone. Compare ranks including automatic delivery alone, test different interpretations of the same subspace and assess stability across unseen singers and songs. Avoid counting existing slider effects twice or removing them before estimation. See the [estimation protocol](knowledge/expression/dimensions.md).

### R5. Test controlled synthesis

Reuse the [matched audition](knowledge/singer-profile.md#matched-auditions) and the R2 interface. Start with baritone versus tenor, then the two tenors and the two sopranos. Compare “ee” and “oh” on a shared note, then different vowels, pitch sequences, effort changes, transitions and connected phrases. Vary one group at a time and swap singer and interpretation independently. Test tract geometry, source, resonance tuning, register response, effort and timing before combining changes.

Where a credible class reference exists, move a profile towards and away from it within feasible bounds. Include the unchanged singer and compare recognition on fresh takes with naturalness and intelligibility. Keep pitch and playback level matched when isolating timbre. Test changes of level separately. A larger acoustic distance alone cannot justify recalibration.

Use the [split and glide comparisons](knowledge/production-parity.md#articulation-checks) to test whether a songwriter needs independent timing or gain for either half of a split, or a separate control for renewed attack. Hold the total duration and following onset fixed. Compare each candidate with the existing division and transition controls. Retain a new control only if listeners can identify the intended change on unfamiliar words without losing intelligibility.

### R6. Test generalisation and application

Test whether identity survives a new interpretation and whether intent survives recasting. Reserve unfamiliar singers, songs and words for transfer, keeping related takes together. For recognition of a known singer, hold out the test performance and provide separate familiarisation material.

Freeze candidates before comparing the current editor. Test blind discrimination, direction, intelligibility and naturalness in complete dry and mixed phrases. Include “Oh”, both Liverpool contexts, new words and accents. Measure how accurately and quickly authors reproduce targets and whether neighbouring choices survive. Select the simplest design within a prespecified tolerance of the best supported alternative. Report unresolved alternatives and synthesiser limitations separately.

## How a result reaches Concert

At any stage, submit a short account of the audible problem, the evidence and its limits, a reproducible comparison and the smallest product change worth trying. For example, a reliable brightness effect can justify a level-matched audition before control selection is settled. An inconclusive result stays here.

For an adopted proposal, identify the affected product increment or schedule a focused follow-up. Update the specification and [shared planner design](knowledge/expression/design.md), then check score and cue preservation, neighbouring sounds, old documents, reset, undo, import, cache invalidation and native versus worker agreement as applicable. Review changed audio by ear and document any new author choice. Keep datasets, external model calls and research panels outside builds and routine CI.

## Reproduction and sources

The [phrase protocol](../benchmarks/expression/protocol.md) and [local protocol](../benchmarks/expression/local-protocol.md) describe the analyses. Run the following with separately cleared inputs. The linked study reports identify revisions and exclusions.

```sh
make expression-study RAVDESS=/path/to/archive
make word-study RAVDESS=/path/to/archive JAMENDO=/path/to/jamendolyrics
make effort-study VOCALSET_TABLES=/path/to/data
```

**Singing, timing and perception**

[Perrotin and d’Alessandro, Interspeech 2016](https://www.isca-archive.org/interspeech_2016/perrotin16_interspeech.html) · [Messa di voce, 1999](https://pubmed.ncbi.nlm.nih.gov/10335642/) · [Gordon et al., 2011](https://www.frontiersin.org/journals/psychology/articles/10.3389/fpsyg.2011.00352/full) · [Zhang and Zhu, Interspeech 2021](https://www.isca-archive.org/interspeech_2021/zhang21i_interspeech.html) · [Clayton’s exploratory Yale undergraduate study, 2013](https://ling.yale.edu/media/321/download?inline=) · [Berndtsson’s KTH synthesis rules, 1995](https://www.speech.kth.se/qpsr/1995/1995_36_1_001-022.pdf) · [Vurma et al., 2025](https://doi.org/10.1121/10.0039581) · [A study of staccato at different speeds](https://pubmed.ncbi.nlm.nih.gov/37689581/) · [Duration judgements for synthetic tones and noise](https://pubmed.ncbi.nlm.nih.gov/11425130/)

**Dimensional analysis and listening methods**

[O’Connor, Dixon and Fazekas, 2020](https://webspace.eecs.qmul.ac.uk/s.e.dixon/pub/2020/OConnorDixonFazekas-CSMC2020.pdf) · [materials](https://github.com/Trebolium/VoicePerception) · [Nakano et al., 2023](https://staff.aist.go.jp/m.goto/PAPER/CMMR2023nakano.pdf) · [Mehrabani and Hansen, 2013](https://www.isca-archive.org/interspeech_2013/mehrabani13b_interspeech.pdf) · [Jolliffe and Cadima’s review](https://doi.org/10.1098/rsta.2015.0202) · [ITU-R BS.1116-3](https://www.itu.int/dms_pubrec/itu-r/rec/bs/R-REC-BS.1116-3-201502-I%21%21PDF-E.pdf)

**Human ratings and audio judges**

[Livingstone and Russo, RAVDESS](https://doi.org/10.1371/journal.pone.0196391) · [paper](https://journals.plos.org/plosone/article?id=10.1371/journal.pone.0196391) · [Livingstone and Russo, S1 Table](https://doi.org/10.1371/journal.pone.0196391.s004) · [Song audio](https://doi.org/10.5281/zenodo.1188976) · [mirror snapshot](https://github.com/bagustris/ravdess_song/tree/5399a0268792063d96c6e80da8d2212bd231af2b/archive) · [mirror](https://github.com/bagustris/ravdess_song/tree/5399a0268792063d96c6e80da8d2212bd231af2b) · [CC BY-NC-SA 4.0](https://creativecommons.org/licenses/by-nc-sa/4.0/) · [Modrzejewski and Radzikowski](https://arxiv.org/abs/2610.13247) · [SongEval](https://arxiv.org/abs/2505.10793) · [SongEval project](https://aslp-lab.github.io/SongEval/) · [SingMOS-Pro](https://arxiv.org/abs/2510.01812)

**SingStyle111**

[SingStyle111, Dai et al.](https://www.cs.cmu.edu/~rbd/papers/singstyle2023.pdf) · [original project page, unavailable when checked](https://www.shuqid.net/singstyle111) · [poster and author contact](https://www.cs.cmu.edu/~music/shuqid/poster_25_Dai.pdf) · [Zenodo item](https://doi.org/10.5281/zenodo.10265401)

**VocalSet**

[VocalSet paper, section 3](https://archives.ismir.net/ismir2018/paper/000114.pdf) · [VocalSet, Wilkins et al.](https://doi.org/10.5281/zenodo.1442513) · [record](https://zenodo.org/records/1442513) · [Faghih and Timoney](https://www.mdpi.com/2076-3417/12/18/9257) · [Donaher's corrected edition](https://zenodo.org/records/10200775) · [pinned secondary study](https://github.com/Eimy-san/vocalset-validity/tree/01af8d8e02bd9c27fb0fb17fe76da2f2faaf61a0/data) · [extractor](https://github.com/Eimy-san/vocalset-validity/blob/01af8d8e02bd9c27fb0fb17fe76da2f2faaf61a0/code/extract_spectral_fast.py) · [attributed CC BY 4.0 subset](https://github.com/mblackman/vocalset-vowel-voicebanks/tree/c48ab544e94e9788fec11be52b365026bb4a017c/source) · [classifier example](https://github.com/Trebolium/VocalTechClass/tree/815c017cf2fb04eb5cd31de6fb85e47682911684/example_ds)

[Original annotation deposit](https://zenodo.org/records/7061507) · [Earlier audio release](https://zenodo.org/records/1193957)

**Public-domain screening**

[Library of Congress National Jukebox bulk metadata](https://data.labs.loc.gov/jukebox/) · [US collection rights](https://www.loc.gov/collections/national-jukebox/about-this-collection/rights-and-access/) · [UK duration rules](https://www.gov.uk/government/publications/copyright-notice-duration-of-copyright-term/copyright-notice-duration-of-copyright-term) · [Schumann-Heink’s 1917 Danny Boy](https://www.loc.gov/item/jukebox-189331/)

**Word timing and matched recordings**

[JamendoLyrics](https://huggingface.co/datasets/jamendolyrics/jamendolyrics) · [archived snapshot](https://github.com/f90/jamendolyrics/tree/f093b7a74e034deac21eb5ea3fc40769b29c35b0) · [licence](https://github.com/f90/jamendolyrics/blob/f093b7a74e034deac21eb5ea3fc40769b29c35b0/LICENSE) · [per-track metadata](https://github.com/f90/jamendolyrics/blob/f093b7a74e034deac21eb5ea3fc40769b29c35b0/JamendoLyrics.csv) · [published automatic alignments](https://github.com/FotiniKrp/Interpretable_Singing_Emotion_Recognition/tree/aa929f2133944f9986c71dc1a2cf0936823eebdc) · [Children’s Song Dataset](https://github.com/equal-singer/CSD) · [Huang and Benetos, MUSDB18 word annotations](https://doi.org/10.5281/zenodo.15547046) · [Audio and vocal stems](https://sigsep.github.io/datasets/musdb.html) · [Hannover vocal modes](https://www.tnt.uni-hannover.de/tnt/en/dataset-vocal-mode) · [NHSS](https://hltnus.github.io/NHSSDatabase/uploads/NUSLicence-GLC-Bidisha.pdf)

**Jamendo tracks screened for timing**

[Embers, Avercage](https://www.jamendo.com/track/1465148/embers) · [One Way Street, The.Madpix.Project](https://www.jamendo.com/track/1530532/one-way-street) · [Crowdpleaser, Jason Miller](https://www.jamendo.com/track/1144143/crowd-pleaser) · [Is It Right?, Lower Loveday](https://www.jamendo.com/track/1559614/is-it-right) · [Bad Side, Rxbyn](https://www.jamendo.com/track/1556580/bad-side) · [Vision, LUNABLIND](https://www.jamendo.com/track/1492699/vision-radio-edit) · [Feel (Stripped), Cortez](https://www.jamendo.com/track/1481500/feel-stripped)

**GTSinger access and restrictions**

[GTSinger, Zhang et al.](https://arxiv.org/abs/2409.13832) · [GTSinger paper, table 2 and appendix](https://arxiv.org/html/2409.13832v1) · [corpus](https://github.com/AaronZ345/GTSinger) · [format](https://github.com/AaronZ345/GTSinger/blob/main/docs/data-format.md) · [Demo](https://github.com/AaronZ345/GTSingerDemo/tree/8dd5a7dbf70884744b34783e06bcbfb5e929d517) · [Mirror](https://github.com/liangsw20/GTSinger/tree/dc6c01fc093514f1e8137f98437328118c937128) · [additional terms](https://github.com/AaronZ345/GTSinger/blob/main/dataset_license.md)

GTSinger remains excluded pending clarification of the additional terms. A software licence or a paper licence alone cannot establish reuse rights for the recordings.
