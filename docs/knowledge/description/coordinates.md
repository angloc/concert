---
type: reference
title: Score coordinates and units
description: How to write score positions, name cue targets and express timing and pitch adjustments in production inputs.
---

# Score coordinates and units

Written positions use `bar:offset`, where `offset` is an integer or reduced fraction of a quarter note counted from zero. `3:5/2` is two and a half quarter notes into bar 3 in any metre. Use the actual bar label, including a pickup's label (`0:0` if the score labels it 0) and any suffix (`12a:0`). If a part contains the same bar label more than once, Concert appends `#1`, `#2` and so on in document order, as in `12a#2:0`. The bare repeated label is ambiguous. Qualifiers count occurrences in the input document. Use the next bar's zero offset for a bar boundary. The final bar also accepts its end offset.

Native checking resolves phrase starts against sung onsets and cue coordinates against the lead clock. An omitted performance supplies no author-defined section names. A [guide occurrence](../../user/formats-v1.md#native-production-input) counts whole words in the selected part, including words held across several notes only once.

The relevant part is implicit in a performance file or a player entry. A note override appends the written MIDI pitch before transposition or `unpitched`, such as `3:5/2:63`. Use the position printed by `concert-score-check` directly in an edit or a cue for that part.

The [Rust clock](../../../crates/engine/src/score/time.rs) stores a zero-based bar index and an exact offset. It reconstructs the qualified label for display. Bar starts accumulate actual durations, including the pickup. The [direct ABC reader](score-format.md#direct-abc-input) labels a short opening bar 0 and starts full bars at 1. It multiplies each written length by the unit length in quarters before advancing the clock. [Decision 0038](../../decisions/0038-exact-score-time.md) sets the arithmetic limits.

The [MusicXML reader](score-format.md#direct-musicxml-input) measures durations and signed offsets in the current divisions per quarter. A chord member uses the previous onset. A backup rewinds the cursor and a forward advances it. The furthest end reached by any voice sets the actual bar length. An offset moves the direction or harmony alone.

## Cues

Production definitions, arrangements with an alternate cue sheet, performance files and cue documents use `"format_version": 1`. Files without that field retain the original units and cue syntax. In a production, `transpose_semitones` shifts sounding pitch. The version applies independently to each document. A named production can reference an older performance file and vice versa. A versioned arrangement can name its own `cues` file relative to its descriptor when it supplies a different lead score. The Wild Rover ensemble uses this to address its chorus cues on the choir score.

A cue document holds its named entries under `cues`. Each entry selects one kind of target.

| Cue | Example | Meaning |
| --- | --- | --- |
| Written position | `{"at": "29:5/2"}` | Position in the lead's written part, resolved on the performed clock. |
| Instrumental section | `{"section": "outro", "offset_quarters": "1/2"}` | Offset in quarter-note units from the section start. Omit the offset for the start itself. |
| Sung word | `{"word": "oh", "occurrence": 1, "edge": "onset"}` | One-based occurrence in the lead, at `onset` or `end`. |
| Elapsed time | `{"elapsed_seconds": 3.5}` | Seconds from the production origin. |

In a written gap, a cue follows the performed span assigned to the gap. When an instrumental span is inserted at a written boundary, a cue at the boundary follows the later event and a section cue can address the inserted music. Legacy `beat` cues use a zero-based phrase index or an instrumental section and an offset in eighth notes. To migrate one, locate the written phrase start and add half the old offset in quarter notes, or keep the section name and halve its offset. Rename legacy `elapsed` to `elapsed_seconds`. See the [Danny Boy cues](../../../songs/danny-boy/cues.json).

## Sung boundaries

A [performance mapping](../performance/performance-map.md#mapping-and-identity) addresses written anchors within a role and phrase. A joined event retains both written occurrences. A word cue follows the first onset or final release of the mapped word. A split keeps the source occurrence on both events. Its internal division leaves the outer word cues and all later occurrence numbers intact. Score cues continue to use the metric clock.

## Performance and instrumental units

`pickup_quarters` is the phrase length to which the pickup stretch applies. An instrumental section gives `duration_quarters` on the score clock and `performed_quarters` at the written tempo. `cadence_stretch` scales the first half of a quarter note in that section. Syllable settings use `late_seconds` for a timing correction and `pitch_slide_semitones` for a pitch excursion. `breath_length_seconds` sets a phrase's breath duration. Vibrato, pitch breaks and voice instability name the units of their component values. Vibrato extent and pitch-break height use semitones. Onsets, delays and durations use seconds. Voice instability uses cents for pitch jitter and decibels for level jitter.

See the [description model](model.md#instrumental-performance) for note overrides and player settings.
