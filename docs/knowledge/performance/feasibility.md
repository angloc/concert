---
type: architecture
title: Performance feasibility
description: Vocal timing measurements and cost-based compromise selection, with the planned permission layers and preflight.
---

# Performance feasibility

The audio build chooses vocal compromises before synthesis and writes `build/reductions.json`. Use `concert-feasibility` to inspect the full resulting plan. Permission layers and integrated preflight are planned in [PROJECT_PLAN.md](../../../PROJECT_PLAN.md).

## Plan measurements

[The checker](../../../src/concert/performance/feasibility.py) reads the performed segments, pitch track, score labels and fitted shapes for the cast singer. Use the same `BIDE_LEGATO` settings as the render when inspecting an experiment. It writes one JSON row per syllable in score order. Line and syllable indices start at zero.

- `open_ms` counts 1 ms frames in the vowel during which none of the four modelled oral constriction tracks falls below a 1 cm diameter. Less than 50 ms raises `open-time`.
- `target_error` gives the smallest root-mean-square distance from the vowel's articulator target on an open frame, scaled by the fitter's per-articulator scales. For a diphthong it reports the nucleus and glide in the first and second halves respectively. A window with no open frames returns null. A measured error above 0.35 raises `vowel-target`.
- `consonants` gives the planned duration and reference floor of each onset and coda in milliseconds. The floor is 70% of the nominal consonant duration after the planner's cluster shortening. Any value below its floor raises `consonant-floor`.

A syllabic sonorant has a `carrier_ms` field. An interval shorter than 50 ms raises `carrier-time`. These flags locate timing pressure. The threshold comparisons with recorded listening are in [listening verdicts](listening-verdicts.md#plan-measurements-and-listening). The checker writes no audio.

## Idea

Register is the ideal a performance aims at, not a setting. A singer at speed does not switch to a casual register. They give ground syllable by syllable, and only where the note cannot carry the ideal form. Each departure from the ideal is a *compromise*, justified by need.

The accent, the singer and the performance can each restrict which compromises are allowed, or require some. A demand that cannot be met with the permitted compromises is reported, not quietly mangled.

The solver checks the fitted singer and the performed timing, so the same cluster may be kept on one note and reduced on another.

## Terms

- **Ideal.** Each syllable in its careful form: citation phones from the lexicon and accent, full consonant durations, vowel targets reached, and the line's voice colour.
- **Demand.** What the score and the interpretation ask of the syllable: note length, pitch, loudness and colour.
- **Capacity.** What the singer can do: the minimum duration of each gesture (set by the articulator time constants in `src/concert/voice/gest.py`), the singer's range, and how far phonation can move at a given pitch and loudness. It is to come from the [singer profile](../singer-profile.md); capacity is not yet per singer.
- **Feasible.** A syllable is feasible when its realisation fits within the demand, given the singer's capacity. The test is computed from the plan (`build/perf.json`) before rendering. The current diagnostics measure open time, vowel target attainment and consonant duration floors.
- **Compromise.** A transformation that moves a syllable away from the ideal to make it feasible. Each compromise has a cost. The inventory is in [compromise inventory](compromise-inventory.md).

## Units

Feasibility is judged per syllable; stacking cost is counted per word ([decision 0001](../../decisions/0001-feasibility-units.md)). The score fixes each note's time, so each note must hold its own consonants and vowel, and a shortfall on one note is not absorbed by another. Compromises that cross syllables within a word, such as "mount-n" passing the lost vowel's time to "moun", are evaluated over the word.

## Borrowing time

Three kinds, treated differently ([decision 0002](../../decisions/0002-time-borrowing.md)):

1. **Part of the ideal.** Onset consonants are sung before the beat so that the vowel lands on it. `src/concert/performance/perform.py` already places onsets before the syllable's time. Not a compromise; no cost.
2. **Compromise.** A neighbouring vowel is shortened to make room for a consonant or cluster, as the `fit` clamp does. The rhythm the listener hears is unchanged. Cheap; the solver may choose it.
3. **Performance decision.** The beat itself moves: holding back, rushing, cutting a note short. This changes the rhythm, which is interpretation, so it is never applied automatically. A shortfall warning may suggest it.

## Cost and selection

Cost approximates the loss of intelligibility or style. Compromises that listeners recover without noticing are cheap, such as degemination and assimilation. Deletion costs more. A weak form of a content word costs most.

Stacking cost is superadditive and counted per word: two compromises on one short word cost more than the sum of their costs, so the solver prefers to spread them. This stops a weak "you" from also coalescing into "it-shuh".

Selection is per line. The solver tries applicable candidates in order of total cost, syllable index and rule id. It accepts the first candidate that reduces measured shortfall without increasing it on any syllable, then recalculates candidates and stacking costs. Each deficit is measured as a fraction of its threshold. The pass stops when the line is feasible or no remaining candidate improves it.

`reductions.json` records each choice with its cost, the stacking premium, the measured shortfall it addressed and the before-and-after measurements of every syllable affected by that choice. Indices start at zero.

## Permission layers

Not yet built.

Each layer may mark a compromise as:

- **forbidden:** never applied;
- **permitted:** applied only under pressure (the default for everything in the inventory);
- **mandated:** always applied, whatever the pressure. A mandate is part of the ideal for that style, not a true compromise: for example the Irish monophthong GOAT, or "an'" if a song's style calls for it.

The layers are the catalogue defaults; the accent (`accents/<name>/accent.json`); the singer (`singers/<name>/`); and the performance, meaning the song interpretation, down to the line or the word. The emphasis mark for contrastive words belongs to the performance: it forbids weak forms and stacking on that word.

Precedence: accent over singer over performance ([decision 0003](../../decisions/0003-permission-precedence.md)). The performance decides only what the other two leave open.

## Shortfall

Integrated preflight is not yet built.

If the permitted compromises cannot make a syllable feasible, preflight reports:

- the place: line, syllable and phone;
- the size of the shortfall, for example milliseconds missing, or a target missed by a given amount;
- the compromises tried;
- the remedies, cheapest first: a forbidden compromise that would rescue the syllable, or a performance change to the beat.

The user can then permit the compromise, change the demand (the tempo or the note), or accept the result. By default preflight warns and renders the best feasible version; a strict mode refuses ([decision 0004](../../decisions/0004-shortfall-default.md)).

## Prerequisites

Feasibility is only meaningful if the model renders the ideal correctly; see [model corrections](model-corrections.md). Thresholds and costs are calibrated against [listening verdicts](listening-verdicts.md).

## Relation to current code

[The compromise solver](../../../src/concert/performance/compromises.py) uses the [phonetic transformations](../../../src/concert/diction/connected.py) and the same [measurement code](../../../src/concert/performance/feasibility.py) as the checker. It evaluates only the candidate line using the score's pitch track and the cast singer's fitted shapes. The chosen phone and gesture changes are written into `perf.json` and used by synthesis. The existing `concert-preflight` reviews a finished render.
