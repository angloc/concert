---
type: architecture
title: Sung words and articulation
description: How lyric alignment, pronunciation, stress, emphasis and musical accent guide the shared singer.
---

# Sung words and articulation

The historical commands below require the [last checkout with the Python application](https://github.com/angloc/concert/tree/a0a7c72dcdaa319f21e4c60430808b305547c2a3).

Native and offline phrase requests can opt into articulation. The [songwriter controls](../../i33-specification.md#songwriter-controls-for-stress-and-pronunciation) in the offline editor apply to individual occurrences. The editor asks the same phrase planner for note counts, stress sources and vowel durations before accepting a reading. [Decision 0037](../../decisions/0037-sung-word-stress.md) applies to both native and offline performances.

The bundled editor overlays [delivery choices](../../user/formats-v1.md#offline-pronunciation-edits) on a copy of the selected phrase before planning the cast member. A joined sound reports the same note count and vowel times at both written positions. The accent supplies the list of eligible vowel targets. The mixer consumes the written phrase’s random draws before substituting the edited vocal events so later phrases keep their timing.

The proposed [performance map](performance-map.md) is not yet built. It allows a change in sung count through an explicit reassignment. The following guide and phrase rules describe existing assignments.

## Whole words in the shared engine

The [phrase resolver](../../../crates/engine/src/lib.rs) joins lyric fragments before looking up the word. The result retains the original fragment in `text`, the assembled spelling in `word`, the assigned notes and the vowel’s lexical stress in `phones.stress`. Stress values are primary (1), secondary (2) and unstressed (0). A phrase boundary cannot split a word, even across a tie or a held vowel.

[Weak forms](../../../crates/engine/src/diction.rs) require a word on the function-word list with one unstressed vowel. The line preview and production mixer both use the resulting `weak` flag. In “bound for California”, only the preposition qualifies. Moving a hyphen without changing the word or its note assignments leaves the sound unchanged.

The [Python reference](https://github.com/angloc/concert/blob/a0a7c72dcdaa319f21e4c60430808b305547c2a3/src/concert/performance/perform.py) still checks individual fragments. Compare written notes, phones and lexical stress separately from the intentional change to weak forms. The timing of the final glide remains a separate listening question.

## Audition a phrase

The [shared resolver](../../../crates/engine/src/articulation.rs) accepts an optional `articulation` object in the low-level phrase request for resolve, plan, preview or a phrase in a mix. Omission retains the existing sound and timing. An empty object enables lexical stress and short within-word glides. Set `stress` or `glides` to false to switch off that automatic effect for comparison. Explicit syllable choices take precedence. This is internal engine input, separate from the authored production and portable editor documents.

For a three-syllable phrase the following example places the main stress on the middle syllable and joins the last vowel through an existing glide.

```json
{
  "articulation": {
    "syllables": [
      {},
      {"stress": "primary", "emphasis": "subdued"},
      {"connection": "glide"}
    ]
  }
}
```

If supplied, the array must match the sung syllables exactly. Held notes share their syllable’s choice. Empty entries inherit. The resolver retains lexical stress in `phones.stress` and reports the effective choices under `articulation` on each syllable.

- `stress` accepts `primary`, `secondary` or `unstressed`. A new primary displaces the inherited one within that word. Two explicit primaries conflict. The [timing pass](../../../crates/engine/src/timing.rs) gives a primary vowel 55% of its shortfall below 200 ms from its own trailing consonants, retaining at least 35% of their nominal time. Secondary stress takes half that adjustment. Both firm the attack without a fixed gain increase.
- `word_emphasis` belongs on the first syllable. It follows the effective primary stress, falling back to the first secondary and then the first syllable. The resolved `emphasis_source` identifies word, syllable or default. A local `normal` overrides the word choice.
- `emphasis` accepts `subdued`, `normal`, `emphasised` or `strongly-emphasised`. It adjusts tension, breath and the level envelope independently of the written dynamic. The sustained level offsets are −3, 0, +3 and +6 dB respectively. The word and syllable choices never add together. Positive emphasis prevents weak-form reduction.
- `connection` accepts `glide` or `separate`. A glide caps an existing Y or W approach at 32 ms. A separate vowel requires its own reading and assignment. A request that would have to invent a vowel or a glide fails.
- `transition` accepts `earlier` or `later` on a diphthong in the selected accent. The [renderer](../../../crates/voice/src/gestures/mod.rs) centres the movement at 38% or 78% of the vowel. The phrase packet uses bits 4 and 5 of the segment flags respectively. Neither bit set preserves the original curve. Reject a turn too short for the renderer’s 4 ms minimum move.

These timings are initial listening settings. They retain the notes and do not establish a preferred pronunciation by themselves.

## Shared design

The following flow shows how the proposed engine combines the three sources of prominence before synthesis.

```mermaid
flowchart TD
    Score[Written score and lyric] --> Align[Word and note alignment]
    Guide[Pronunciation guide] --> Diction[Resolve syllables and stress]
    Accent[Lexicon and singer accent] --> Diction
    Align --> Diction
    Diction --> Plan[Plan articulation]
    Score --> Music[Musical accents and clock]
    Music --> Plan
    Edits[Performance emphasis and edits] --> Plan
    Plan --> Check[Check timing and feasibility]
    Check --> Voice[Voice gestures]
    Check --> Report[Resolved choices and diagnostics]
```

- **[Score model](../../../crates/engine/src/score/lyrics.rs)**. The engine groups written syllables by part, voice and verse. Each word retains the text and the note indices for each syllable, including ties and extensions. A separate guide pairs a reading with each assigned syllable. A missing stress inherits, while explicit unstressed overrides it. A different syllable count requires a new assignment. The [ABC](../description/score-format.md#direct-abc-input) and [MusicXML](../description/score-format.md#direct-musicxml-input) readers supply these assignments. The [native guide checker](../../../crates/cli/src/check/guide.rs) selects word, occurrence and accent variants. The [engine](../../../crates/engine/src/interpretation.rs) decodes guide choices separately from the written lyric. The [cast planner](../../../crates/engine/src/performance.rs) applies the guide to syllable events. The editor builder embeds the native selections in each [voice catalogue](../../../tools/concert_tools/page/editor.py). The [offline worker](../../../web/prosody/source-worker.js) sends them to the same planner. Local edits take precedence field by field. Only the local choices travel with the portable edits.
- **Diction**. The [engine](../../../crates/engine/) resolves the whole word first. The first syllable can carry a marked reading for the assigned word. A different spelling or assignment count fails before rendering. Match variants to the selected accent, syllable count and guide. Use a weak form only for an eligible whole word in context. Select a single reading with an explanation or report ambiguity. A glide has no independent vowel centre. A diphthong has one centre with a changing shape. Separate vowels each have a centre. Retain the distinction through timing and synthesis.
- **Performance**. The phrase resolver handles local choices. Production guides inherit pronunciation, stress and connection independently. A more specific primary replaces the previous primary. Resolve each field separately under [decision 0035](../../decisions/0035-performance-defaults.md). The lexicon supplies defaults. A word guide can override them and a local occurrence can override the word guide. Moving the primary stress replaces the inherited primary in that word. Reject contradictory instructions at the same scope. Preserve the difference between automatic and explicit neutral values. Keep the stress pattern, expressive emphasis and musical accents separately inspectable.
- **Hosts**. The [editor](../../../web/prosody/) and [native command](../../../crates/cli/) pass the same authored choices to the engine. Scope local edits to production, vocal part, verse, written word occurrence and, where needed, syllable. Revalidate alignment on a variant change. Retain the previous valid edit if resolution fails. Save overrides and portable score information, then recompute inherited values on load. Invalidate affected phrase plans, including neighbouring transitions where necessary.

## From intention to sound

A stressed vowel should have time to reach a distinct shape. Prefer a clear onset and sustained vowel over a fixed gain boost. On a short note, assess how much time the surrounding consonants and glides occupy. Allow overlap and redistribution within the singer's permitted limits. Respect [consonant timing](consonant-timing.md), [feasibility](feasibility.md), explicit edits, rests, ties and the shared clock. Report unresolved conflicts at the word and written coordinate.

For lighter syllables, allow connected movement and accent-appropriate vowel reduction. Keep a glide moving into the next vowel without a separate attack or sustained intermediate vowel. On a long diphthong the singer can sustain the first shape and turn towards the second near the end. Respect an explicit transition setting. Let vocal energy, tone colour, attack, timing and vibrato respond to emphasis within the singer's range. A long or high note can remain light. A quiet syllable can carry the main stress.

## Listening and regression checks

In [The Leaving of Liverpool](../../../songs/leaving-of-liverpool/score.abc), use both lines starting at `7:0` and `19:0`. The [lexicon](../../../songs/leaving-of-liverpool/lexicon.txt) already assigns primary stress to the third syllable. At revision `655d1ca`, the native written plans gave its vowel about 119 and 113 ms respectively. The preceding vowel had about 764 ms in both. These are timing observations. They do not establish how many syllables a listener hears.

Compare the original, stress correction alone, glide correction alone and both together. Keep the singer, accent, score, seed and listening level consistent. Ask listeners which syllable stands out, how many they hear and whether the rhythm sounds natural. Check the four-syllable ending against an intentionally separate five-syllable example with compatible notes. Test a different word, accent and singer too. Keep fixes general. Never encode a song-specific timing or gain adjustment in the model.
