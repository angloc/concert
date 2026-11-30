---
type: reference
title: Compromise inventory
description: The declared vocal compromises, their costs and how they reach the synthesis plan.
---

# Compromise inventory

[The inventory](../../../src/concert/diction/connected_speech.json) declares each compromise's id, source, cost and examples. Costs are relative. Each additional compromise on a word adds a penalty to the candidate's base cost. A change across a word boundary pays the penalty on each word it changes.

| Family | Entries |
|---|---|
| Connected speech | Weak forms, preconsonantal and prevocalic t/d-deletion, degemination, place assimilation, yod coalescence, syllabic sonorants and linking glides |
| Timing | Limit overlap with adjacent vowels, borrow vowel time for the coda, or shorten consonants to give the vowel more time |
| Articulation | Allow earlier vowel movement and a slower approach to the target |
| Singing habits | Hold or release a line-final voiced stop |

The phone, stress and word-boundary conditions describe where a transformation makes linguistic sense. The [feasibility check](feasibility.md) supplies the timing decision. A syllabic sonorant carries the note in place of the vowel. Its duration is measured as `carrier_ms`.

Additional high-pitch vowel modification and relaxation towards a clearer phonation are declared for future use. The solver needs a calibrated improvement criterion before it can choose them. The model's ordinary pitch-dependent vowel opening still applies. The existing `BIDE_LEGATO` controls can reproduce diagnostic trials. Set `reduce` to a list of ids to restrict the solver, or to false to compare the plan without automatic compromises.
