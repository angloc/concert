---
type: reference
title: Consonant timing
description: How the plan shares a short note between consonants and vowel, the keepcons switch, and the evidence that fast Danny Boy is within human rates.
---

# Consonant timing

## Release across a word boundary

The shared singer marks the first segment of a word from the note packet's word-onset flag (bit 6). When a final /d/ immediately precedes the next word's /f/, closure takes 55% of the stop. Tongue relaxation lasts 24 ms and lip preparation begins 6 ms before /f/. This leaves room to hear the release without moving either note. A rest, an internal syllable boundary or a different following sound keeps the usual gestures. The [audition tests](../../../crates/engine/tests/audition.rs) compare matching sounds with different word boundaries.

People sing at speed by shrinking vowels while their consonants stay close to speech durations. The model must do the same before compromises are judged.

By default the plan does the opposite on short notes: it guarantees the vowel 42% of the syllable and squeezes codas to as little as 35% of their table length. The `cons` switch shrinks them further.

The `keepcons` switch reverses this: consonants keep at least 70% of their table length, and the vowel absorbs the tempo down to a floor of 50 ms or 15% of the syllable. `keepcons` stays optional. The [compromise inventory](compromise-inventory.md) includes shortening consonants below that floor. With the model corrections in place, the recorded 1.75× listening found both settings intelligible. The [plan comparison](listening-verdicts.md#plan-measurements-and-listening) shows the longer consonants substantially reduce open vowel time in short syllables.

## Rates

Danny Boy at 1.75× is well within human rates:

| Measure | Rate |
|---|---|
| Danny Boy at 1.75×, whole line | 2.5–2.9 syllables/s |
| Danny Boy at 1.75×, shortest syllables | 185–240 ms (about 4–5.4 syllables/s) |
| Typical English speech | about 4 syllables/s |
| Maximum repetition rate (diadochokinesis) | 5–7 syllables/s |

Failures at that tempo are therefore faults of the model, not limits of singability.
