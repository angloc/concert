---
type: architecture
title: Performance feasibility
description: Vocal timing measurements and cost-based compromise selection, with permission layers and the preflight report.
---

# Performance feasibility

The historical commands below require the [last checkout with the Python application](https://github.com/angloc/concert/tree/a0a7c72dcdaa319f21e4c60430808b305547c2a3).

The audio build chooses vocal compromises before synthesis and writes `build/reductions.json`. Use `concert-feasibility` to inspect the full resulting plan. The [preflight report](#shortfall) records unresolved shortfalls before synthesis.

## Plan measurements

[The checker](https://github.com/angloc/concert/blob/a0a7c72dcdaa319f21e4c60430808b305547c2a3/src/concert/performance/feasibility.py) reads the performed segments, pitch track, score labels and fitted shapes for the cast singer. Use the same `BIDE_LEGATO` settings as the render when inspecting an experiment. It writes one JSON row per syllable in score order. Line and syllable indices start at zero.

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
- **Capacity.** What the singer can do: the minimum duration of each gesture (set by the articulator time constants in `src/concert/voice/gest.py`), the singer's range, and how far phonation can move at a given pitch and loudness. The [singer profile](../singer-profile.md) declares pitch range and slide agility. Gesture time constants and phonation limits are shared by the model.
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

Candidates with identical performed segments share an assessment for that phrase, which keeps the pitch track and fitted shapes fixed. Distinct candidates also reuse vowel measurements when their targets, sample times, settled articulator values and gestures within the window agree. The window includes overlapping gestures from other syllables.

An unedited production plan records the pitch interval read during each lead phrase's compromise search. A single-line audition can reuse the saved segments, decisions and diagnostics of an unedited phrase when its recorded interval has the same pitch samples. The planner rebuilds the shared control tracks, breaths and timeline so the audition uses the same clock and context as a full plan.

`reductions.json` records each choice with its cost, the stacking premium, the measured shortfall it addressed and the before-and-after measurements of every syllable affected by that choice. Indices start at zero.

## Permission layers

Each declaration is a `permissions` object whose keys are implemented rule IDs from the [compromise inventory](compromise-inventory.md). Choose one of these settings.

- `"forbidden"` excludes the rule.
- `"permitted"` lets the solver use the rule under pressure. The catalogue supplies this default.
- `"mandated"` applies the rule wherever it is applicable, even when there is no shortfall. Mandates run before optional compromises, in catalogue order, and carry zero cost.

The accent profile has first say, followed by the singer's `profile.json`. The performance can decide only where those files are silent ([decision 0003](../../decisions/0003-permission-precedence.md)). In `performance.json`, a phrase's `words` entry overrides the phrase and the phrase overrides the whole performance. Key each word entry by the score position of its first sung syllable, using the same `bar:beat` notation as the phrase start. The word mark covers all syllables of that occurrence. For a rule that touches two words, a prohibition on either takes precedence over a mandate on the other.

This entry keeps the final D of “and” before “I must bide” in the Danny Boy phrase that starts at `9:5/2`.

```json
"words": {
  "10:5/2": {
    "permissions": {"td-prevocalic": "forbidden"}
  }
}
```

Set `"emphasis": true` in a word entry to rule out weak forms and allow at most one transformation touching that word, including mandates. Each selected rule's `permission` in `reductions.json` records the governing setting and source.

## Shortfall

Preflight checks the completed vocal plan and writes `plan-check.json` even when the check refuses a performance. The report contains one row per unresolved syllable, or an empty list if the plan passes. Each row includes the following fields.

- The line and syllable (zero-based in the file, one-based in the terminal), word and nucleus phone. The consonant measurements give the affected consonants and their duration floors.
- The measurements and `deficits`, expressed as fractions of the thresholds used by the solver. The measurements retain milliseconds and vowel target error, so the timing or shape deficit can be read in its original units.
- The applicable compromises the solver tried, the outcome of each, and why a shortfall remains.
- The measured remedies that improve the syllable without worsening another. These are ordered by compromise cost, including the stacking premium, with ties broken by syllable and rule ID. Each remedy records the governing permission source and the deficits that would remain. A suggestion to change timing follows these remedies because the solver does not price moving a beat. Both a permission change and a timing change require consent.

By default the audio build warns and uses the best plan the solver found. `concert-reference render --strict` reports the same shortfalls and stops the build before synthesis ([decision 0004](../../decisions/0004-shortfall-default.md)).

### Danny Boy acceptance

The owner accepted the 13 vowel-glide warnings for the default [Danny Boy production](../../../songs/danny-boy/production.json) at its written tempo on 30 November 2026. Every syllable met the vowel-open-time and consonant-duration floors. The performance retains the final D in “and I must bide”.

### Liverpool audition

The [Liverpool production](../../../songs/leaving-of-liverpool/production.json) at 104 bpm flags 18 syllables with its earlier AY glide and two local timing edits. The tempo-only 104 bpm audition flagged 29. The earlier audition at 112 bpm flagged 42, and the 96 bpm trial with its original articulation flagged 25.

## Prerequisites

Feasibility is only meaningful if the model renders the ideal correctly; see [model corrections](model-corrections.md). Thresholds and costs are calibrated against [listening verdicts](listening-verdicts.md).

## Relation to current code

[The compromise solver](https://github.com/angloc/concert/blob/a0a7c72dcdaa319f21e4c60430808b305547c2a3/src/concert/performance/compromises.py) uses the [phonetic transformations](https://github.com/angloc/concert/blob/a0a7c72dcdaa319f21e4c60430808b305547c2a3/src/concert/diction/connected.py) and the same [measurement code](https://github.com/angloc/concert/blob/a0a7c72dcdaa319f21e4c60430808b305547c2a3/src/concert/performance/feasibility.py) as the checker. It evaluates only the candidate line using the score's pitch track and the cast singer's fitted shapes. The chosen phone and gesture changes are written into `perf.json` and used by synthesis. The existing `concert-preflight` reviews a finished render.
