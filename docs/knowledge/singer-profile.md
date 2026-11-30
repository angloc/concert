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

## What is built

[`singers/<name>/profile.json`](../../singers/) holds a name, a description, the voice settings, the microphone colouring and optional vocal compromise permissions. [src/concert/diction/singer.py](../../src/concert/diction/singer.py) loads it. `singers/<name>/targets.json` holds the singer's target formants and a starting posture for each vowel and approximant; `concert-fit --singer <name>` fits the singer's shape table from them into `build/<name>/shapes.json` ([decision 0023](../decisions/0023-shapes-fitted-per-singer.md)). Two profiles exist:

- `baritone`: the original bide singer, a 16.3 cm male tract (K 1.0) with the source calibrated for male pitch;
- `female`: the Danny Boy re-casting, a uniformly scaled male tract (K 0.84), a lighter source and formant tuning (`ftune` 1.2). It is not female anatomy.

The audio production selects a singer and a transposition in semitones. [Danny Boy’s performance](../../songs/danny-boy/performance.json) declares the middle-aged, ageing and ghost overlays. [The voice module](../../src/concert/voice/persona.py) applies them to the selected profile.

## What the model fixes today

- **Tract.** A 44-section area-function tube with a nasal port, side cavities, wall loss and lip radiation, 16.3 cm long in its neutral state. Each singer's shapes are fitted to that singer's targets, but both singers hold the same typical male targets, so a voice differs from the 16.3 cm tract only by uniform scaling (K).
- **Source.** A glottal flow waveform with one shape parameter, Rd, from breathy to pressed. Rd comes from tension, breath, loudness and pitch through hand-tuned formulas, one of which assumes a male pitch near 170 Hz.
- **No fold mechanics.** Pitch is prescribed by the score. There are no registers or breaks between them, no breath capacity, and nothing that knows a note is out of range. Only the tract acoustics and the heuristics limit the output.

## What is configurable today

| Setting | Controls |
|---|---|
| `K` | tract length: formants scale by 1/K |
| `singers/<name>/targets.json`, fitted by `concert-fit` | vowel and approximant postures for any set of formant targets |
| `LH`, `EP` articulators | larynx lowering and epilarynx width |
| `rd`, `nv`, `nu`, `nm`, `jit`, `shim`, `flut`, `jhi` | source shape, noise and irregularity |
| `xpose`, `xvib`, `xam`, `aflut` | transposition, vibrato and amplitude modulation (song or persona, not singer) |
| `ftune`, `lev` | formant tuning (the vowels whose F1 the jaw raises: AE, EH, ER, EY, IH, IY) and level-correction strength |

## Capacity today

Capacity is not yet per singer. Every singer shares the same gesture time constants, and no profile states a range, registers or breath. Articulator approach speed is set per gesture by a stiffness (`dv`) and release curves such as the `u**2.2` stop release, and consonant durations by `src/concert/performance/perform.py`. These are the numbers an agility field would bound. The profile fields that could make capacity per singer are listed in [open questions](open-questions.md).

## Measurable profile

Not yet built (increment I17). A profile is to state measurable quantities: a formant table per vowel, pitch range, register transitions, vibrato rate and extent, breathiness and agility. Engine settings are derived from those quantities by fitting, as `src/concert/voice/fit.py` derives vowel shapes from formant targets. A persona becomes a preset of a few named perceptual controls, such as tension, breathiness and age. A profile stated this way can later be measured from recordings of a consenting singer (deferred increment I18). Decision: [0020](../decisions/0020-measurable-singer-profiles.md).

## Personas

Personas (middle-aged, ageing, ghost) stay separate from the profile. Each is an overlay that modifies it, for example adding irregularity for ageing. Whether overlays should face the feasibility test is an [open question](open-questions.md).

## Calibration

Values tuned on one profile do not automatically hold for another. The [line 4 trials](performance/model-corrections.md#retired-trials) illustrate why calibrations such as sibilant aperture need listening checks at the target tract length.
