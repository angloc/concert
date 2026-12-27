---
type: architecture
title: Singer profile
description: Who is singing, independent of any song - the profile fields that exist, what the model fixes and what is configurable, and personas as overlays; read before adding a singer or a profile field.
---

# Singer profile

## Idea

A singer profile states who is singing, independently of any song: what the voice sounds like, and what it can and cannot do. Feasibility is then judged against a particular singer, so the same score can be comfortable for one profile and impossible for another. Choosing the profile is a casting step, much as a singer recognises a song their voice cannot sing.

The profile supplies two things to the design for planning a performance within its limits:

- the **capacity** that a syllable's demand is tested against ([feasibility](performance/feasibility.md));
- the **singer layer** of permissions over the [compromise inventory](performance/compromise-inventory.md): which compromises this singer forbids, permits or mandates. In conflicts the accent outranks the singer, and the singer outranks the performance ([decision 0003](../decisions/0003-permission-precedence.md)).

## Profile and fit

Each cast voice has a [profile](../../singers/) and a table of vowel and approximant targets. [The profile loader](../../src/concert/diction/singer.py) supplies the acoustic targets and capabilities to the fitter, planner and score checker. The baritone uses the 16.3 cm reference tract. The legacy female recasting uses a uniformly scaled 13.692 cm tract and a lighter source. The tenor, second tenor, bass, contralto and two sopranos describe individual neutral area functions and source settings. Their area functions and formants are reconstructed engineering starting points. They require calibration against recordings before making claims about anatomical or measured accuracy.

| Field | Units and interpretation |
| --- | --- |
| Tract length | cm in the neutral posture. The renderer derives its tract scale from this length. |
| Neutral area function | Optional `tract_area_cm2` pairs of fractional distance from glottis to lips and positive cross-section in cm². The fitter, renderer and jaw tuning use the same profile geometry. |
| Formants | F1 through F4 in Hz for the actual tract. The steady fit tolerance for the audition is 5% per formant. |
| Pitch range, comfortable range and register transition zones | Inclusive sounding MIDI semitones, with middle C at 60. The score check reports notes outside the declared pitch range after transposition. |
| Vibrato rate and extent | Cycles per second and peak pitch displacement in cents. The planner uses these bounds before variation and note shaping. A performance can override vibrato on individual notes. |
| Breathiness | Relative amplitude of voiced breath noise at the model’s reference excitation. This provisional gain maps directly to the renderer. |
| Pitch agility | Maximum rate in semitones per second for a written continuous pitch slide. |

The fitter converts the targets to the reference tract and records the fitted postures and resonances in `build/<singer>/shapes.json`. The renderer uses the postures with the cast scale. The [audition](../../songs/voice-audition/) reports the fit after applying that scale. The [feasibility report](performance/feasibility.md) measures vowel transitions against a separate normalised posture error threshold of 0.35.

The profile’s `model_defaults` hold source shape, source and tract voicing gains, flutter, jitter, shimmer, air and wall parameters, constriction settings, high-note formant tuning and level compensation. The register zones are provisional casting and audition targets. The [Python loader](../../src/concert/diction/singer.py) and [Rust resolver](../../crates/engine/src/preview/singer.rs) use the first transition when the singer declares a non-zero change in glottal pulse shape (`register_rd_delta`). The [voice packet](../../crates/engine/src/preview/packet.rs) carries the bounds, the singer’s breath noise and the seed 7000 + 13 × phrase index + singer variation seed. The same calibrated tract provides the first formant and its sensitivity to jaw opening for high notes. A missing tuning factor leaves this adjustment off. See the [tenor comparison](performance/listening-verdicts.md#tenor-range-and-register). The engine shares a single glottal flow model across registers and uses common articulation timing constants.

## Ending edits

The Rust audition trial reads `independent_variation: true` in the singer profile. Omission keeps the established sound. The switch belongs to the comparison build, outside the performance document. It applies to the native and offline Rust renderers. Bundled profiles retain the original settings pending [listening review](production-parity.md#ending-edit-comparison).

The [control clock](../../crates/engine/src/preview/tracks.rs) and the [tract curves](../../crates/voice/src/curves.rs) use the same [filtered random walk](../../crates/voice/src/source.rs). In the trial, each variable-length block consumes one seed from its parent. Extending a block leaves subsequent seeds unchanged. The pulse generator reserves the aspiration and frication stream before generating pulses. Voice packet version 5 selects this behaviour with the version 4 phoneme layout. Earlier packets retain sequential draws.

For a performed phrase the planner anchors the dynamics curve at the final syllable’s written fraction of the phrase. It maps elapsed time on either side of that attack separately. An ending stretch then changes only the final part of the curve. Explicit levels still take precedence. Anticipatory gestures and the transition between vowel gains can legitimately change samples before the last attack. This check concerns unchanged earlier gestures, not an arbitrary cut at the note boundary.

## Persona and performance

A persona layers perceptual controls on a profile for a span of a performance. The [persona module](../../src/concert/voice/persona.py) translates age, breathiness, tension, lightness and steadiness to voice settings and track offsets. [Danny Boy](../../songs/danny-boy/performance.json) selects different intensities of age and combines other controls for the ghost. Pronunciation comes from the lexicon and accent. Note-level vibrato, phrasing and glissando belong to the performance.

## Auditions

The [voice auditions](../../songs/voice-audition/) compare the voices on a common score and use a separate range score for each voice. The dry clips share one playback gain. The diction phrases repeat at two speeds, with words available in a transcript. A syllable-level `pitch_slide_semitones` gives a signed semitone displacement from the written note, continuous over the middle 70% of its duration. The slides cross the declared register zones in both directions.

See [decision 0020](../decisions/0020-measurable-singer-profiles.md) for the design and [open questions](open-questions.md) for recording-based calibration.

## Voice identity

In the [Row Home comparison](performance/listening-verdicts.md#cycle-variation-and-phrase-length) the listener could not distinguish baritone from tenor. The profiles do leave measurable differences in sustained vowels. Whether listeners recognise a singer on a new take remains open.

### Matched auditions

Use the [offline worker test](../../baseline/tests/verify_editor_engine.mjs) with each bundled profile and its own compiled calibration. In memory use the [common score](../../songs/voice-audition/common.abc), its lexicon, Irish accent and [soft opening](../../songs/voice-audition/common-performance.json) at 1:0, with no cues or edits. Use the first four arc values. Keep the four half notes and repeat one pitch throughout the opening phrase. Test G3, C4, E4, A4 and C5 within each declared range. This gives 6, 8, 8, 7 and 6 singers respectively. C4 and E4 are common to all eight, though some are outside comfortable ranges. The first phrase has fixed vowel order and quiet vibrato. Results can depend on position as well as vowel.

Use 400 ms of 44.1 kHz mono centred at 1.10, 2.30, 3.50 and 4.70 seconds. For each window use a Hann taper and a 44,100-point transform. Sum power within 5% of each of the first eight multiples of written frequency, rounding both bin boundaries and excluding the upper bin. Convert each share of the eight-band sum to dB with a −50 dB floor. Compare vectors by RMS difference in dB. This describes harmonic balance independently of overall gain.

### Can a new take be matched?

Use C4 and E4 together. Set the profile variation seed in turn to 0, 42, 101, 203, 307, 409, 503 and 607 for every singer. Hold out the same seed for all singers. Average the remaining seven vectors for each singer and choose the nearest mean for each held-out take. Repeat for every seed. Each trial uses both pitches. For a second measure resample the untapered windows to 48 kHz, split into consecutive 480-sample frames and use the three spectral ratios from [balance](../../benchmarks/expression/measure.py).

| Measure | Ee | Ah | Oo | Oh | All four together |
| --- | ---: | ---: | ---: | ---: | ---: |
| Eight harmonics | 61 | 48 | 49 | 56 | 60 |
| Three broad bands | 61 | 59 | 50 | 56 | 64 |

Counts are correct matches out of 64. All four errors using the combined harmonic measure exchanged the two sopranos. For these sopranos the median distance at equal seeds was 1.42 dB, smaller than changing seed within either singer (1.84 and 1.97 dB). For baritone and tenor it was 2.90 dB, against 2.20 and 1.52 dB within singers. These are repeatability checks on one exercise. They give no human recognition rate or evidence of generalisation to new scores.

### Which controls separate the voices?

Each column changes one group from the seed-zero baseline. Use the combined harmonic measure over both pitches and all four vowels.

| Pair | Baseline | Shared tract | Shared source settings | Tuning off |
| --- | ---: | ---: | ---: | ---: |
| Bass and soprano | 7.49 | 2.01 | 7.66 | 7.49 |
| Baritone and tenor | 3.05 | 1.81 | 3.04 | 2.90 |
| Tenors | 2.19 | 1.73 | 1.83 | 2.03 |
| Sopranos | 1.44 | 0.69 | 1.50 | 1.45 |
| Female and soprano | 1.99 | 0.95 | 2.02 | 2.03 |

Shared tract uses baritone length, neutral contour and compiled postures together. Shared source settings use baritone defaults for jit, jhi, shim, rd, flut, nu, nm, lev and gload, its breath noise setting and zero register delta. Tuning off sets ftune to zero. Sharing the tract reduced separation most in these pairs. The controls interact, so differences cannot be added or attributed to individual parameters.

Across the five tested pitches the tuning effect was concentrated on “ee”, especially at A4 and C5. Turning it off barely changed baritone versus tenor separation on the common pitches. Keep the existing profiles pending listening comparisons on fresh takes. These experiments run separately from routine verification.
