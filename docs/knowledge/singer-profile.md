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

## Persona and performance

A persona layers perceptual controls on a profile for a span of a performance. The [persona module](../../src/concert/voice/persona.py) translates age, breathiness, tension, lightness and steadiness to voice settings and track offsets. [Danny Boy](../../songs/danny-boy/performance.json) selects different intensities of age and combines other controls for the ghost. Pronunciation comes from the lexicon and accent. Note-level vibrato, phrasing and glissando belong to the performance.

## Auditions

The [voice auditions](../../songs/voice-audition/) compare the voices on a common score and use a separate range score for each voice. The dry clips share one playback gain. The diction phrases repeat at two speeds, with words available in a transcript. A syllable-level `pitch_slide_semitones` gives a signed semitone displacement from the written note, continuous over the middle 70% of its duration. The slides cross the declared register zones in both directions.

See [decision 0020](../decisions/0020-measurable-singer-profiles.md) for the design and [open questions](open-questions.md) for recording-based calibration.
