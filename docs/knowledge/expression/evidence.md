---
type: evidence
title: Evidence for sung expression
description: Read before changing sung emphasis or articulation to distinguish published observations, present behaviour and hypotheses to test.
---

# Evidence for sung expression

**Keep the author's musical choices small.** A single direction to sing a word more strongly may change several acoustic properties. A release time can also be precise without dictating how to sing the final consonants. The [dimensionality assessment](dimensions.md) asks which combinations of choices a listener could reliably distinguish.

This targeted review covers sung English, controlled singing synthesis, timing and perceptual studies. It includes relevant work in other languages and nonspeech perception where the limits matter. It is not a systematic review. No corpus was fitted. The implementation assessment refers to the bundled Rust editor at `43ef072`. The [proposed design](design.md) is not yet built.

## What the listening reports establish

The listener distinguished the consecutive isolated “Oh” examples more readily than the whole phrases. The shorter “bound” remained hard to distinguish even in close succession. These are observations from one listener with known alternatives. Neither establishes a perceptual threshold.

In the exported Danny Boy comparisons the strong setting raised RMS level over 0.55–0.98 s by about 5.8 dB relative to normal. Across the 3.05 s excerpt the increase was about 0.56 dB. The Liverpool comparison contained two takes of “For I’m bound for California”. The vowel budget fell from 543 to 343 ms, the closing sounds retained about 128 ms and the planned gap grew to 200 ms. The middle of the gap fell quiet. These measurements describe the signal. Whole-phrase RMS cannot establish whether a local contrast is audible. “Bound once more” needs its own comparison.

## Effort, stress and musical accent

[Perrotin and d’Alessandro, Interspeech 2016](https://www.isca-archive.org/interspeech_2016/perrotin16_interspeech.html) tested transformations of sung vowels. Increasing harmonic content together with changing the spectral envelope made soft voices sound more forceful. [Messa di voce, 1999](https://pubmed.ncbi.nlm.nih.gov/10335642/) studied six trained singers. Changes in timbre or vibrato could contribute to increasing perceived loudness even when measured sound pressure level flattened. Neither study supplies a general mapping from word emphasis to vowel duration, pressure or vibrato. The first used signal processing, while Concert generates the voice.

[Articulation](../../../crates/engine/src/articulation.rs) resolves stress and emphasis separately. [Vocal tracks](../../../crates/engine/src/preview/tracks.rs) already apply an emphasis envelope to level, firmness and air. Strong emphasis gives a nominal 6 dB at the envelope peak. Stress weights the first 160 ms of the attack. Colour limits can reduce the available change. [Level settings](../../../crates/engine/src/expression.rs) also include local gain. Explicit primary stress on an already primary “Oh” supplies no new contrast.

**Check** the existing model against gain alone, colour alone and their combination. Compare spectral tilt, harmonic energy, attack slope and clipping of control values across pitches. Ask which word sounds more deliberately sung at a common playback setting, then repeat with local vowel level matched to isolate cues beyond level. Compare to an unedited neighbour. Preserve pitch and singer identity.

[Gordon et al., 2011](https://www.frontiersin.org/journals/psychology/articles/10.3389/fpsyg.2011.00352/full) found differences in neural responses to aligned and misaligned linguistic and musical rhythms. This supports retaining both kinds of information. It gives no fixed acoustic weight for either. Test stressed “for” inside “California” alongside the function word “for”, quiet primary stress and an emphatic weak syllable. Ask listeners to identify both lexical stress and intended focus. Keep the [word and syllable precedence rules](../performance/sung-words.md).

## Timing, movement and closure

[Zhang and Zhu, Interspeech 2021](https://www.isca-archive.org/interspeech_2021/zhang21i_interspeech.html) found that segment duration, sonority and the perceived rhythmic centre influenced where beats fell in English and Mandarin singing. Beat placement varies with context and language. [Clayton’s exploratory Yale undergraduate study, 2013](https://ling.yale.edu/media/321/download?inline=) reported phrase-final lengthening that could displace following beats. Treat that as a hypothesis about phrasing, with no authority to move a locked cue.

The [planner](../../../crates/engine/src/timing.rs) allocates onset sounds before the vowel beat, budgets clustered endings, lengthens line-final consonants and can compress a coda for a short stressed vowel. Written beat, first audible event, vowel onset and perceived beat are different quantities. Compare taps against the beat for vowel-initial, stop-initial and clustered words, both within and at the end of phrases. Compare relative timing in beats and absolute time in milliseconds. Retain explicit positions and the shared tempo map.

[Berndtsson’s KTH synthesis rules, 1995](https://www.speech.kth.se/qpsr/1995/1995_36_1_001-022.pdf) provide an engineering precedent for coordinating musical and phonetic rules. The system allotted 65% and 35% of a diphthong to its two vowels and discussed style dependence. Those shares do not define a continuous transition's midpoint and width. The [voice gestures](../../../crates/voice/src/gestures/) already define two targets for AW and the [packet](../../../crates/engine/src/preview/packet.rs) carries natural and explicitly paired movement. Compare a fixed ratio with a bounded transition measured in milliseconds and an adaptable hold. Track formant movement where measurable and check recognition of the vowel at several tempi. Keep the two sounds of a diphthong distinct from two separate sung syllables.

[Vurma et al., 2025](https://doi.org/10.1121/10.0039581) tested 42 listeners with sung sequences involving /m n l v/. Short consonants could be recognised in favourable conditions. Reverberation and masking changed the benefit of lengthening. This supplies evidence about /n/, with no direct duration prescription for an /nd/ cluster, /d/ release or folk singing. [A study of staccato at different speeds](https://pubmed.ncbi.nlm.nih.gov/37689581/) found little change in vocal tract adjustments between the study's legato and staccato tasks. Avoid assuming that every separation requires a different vowel posture. [Duration judgements for synthetic tones and noise](https://pubmed.ncbi.nlm.nih.gov/11425130/) suggest envelope shape as a possible cue, with limited transfer to sung words.

[Release editing](../../../crates/engine/src/audition.rs) already moves the coda earlier as a unit, ends the nucleus earlier and protects the next onset and final pitch. The 40 ms vowel guard is an implementation limit. Vocal tracks attenuate a deliberate gap after closure. The [boundary model](../performance/consonant-timing.md) also distinguishes /d/ before /f/ from other contexts. An earlier release therefore changes several event times while preserving the coda budget. The listening report cannot tell us which cue was weak.

**Check** short, ordinary and sustained feasible deliveries with the same next attack. Compare “bound for” and “bound once more” separately, then another /nd/ word and another singer. At equal total duration vary only glide timing, nasal share, stop closure or release envelope in turn. Compare connected and separated singing, dry and accompanied. Ask which word ends earlier, whether the /nd/ is intelligible and whether the next word still belongs on its beat. Preserve the closing consonants unless a deliberate pronunciation choice permits a change. See the [listening protocol](dimensions.md#listen-before-choosing-controls).
