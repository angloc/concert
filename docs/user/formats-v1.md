# Song authoring formats, version 1

Use [the JSON Schema](../../shared/schema/authored-v1.schema.json) with Draft 2020-12. Select the matching definition with a fragment such as `#/$defs/production`. The schema covers the documents that make up a song production. Reference existing singer, accent and instrument profiles by name or path. See the [description model](../knowledge/description/model.md#entities) for those resources.

| Schema definition | Fields for a first take | Optional additions |
| --- | --- | --- |
| `production` | `format_version: 1`, `song`, `cast` | `lead`, `arrangement`, `transpose_semitones`, `mix` |
| `song` | `score`, `lexicon`, `performance`, `cues` | `format_version: 1`, named `sections` |
| `arrangement` | `score` for instrumental parts, `vocal_score` for separately written backing parts | `format_version: 1`, `song`, `cast` defaults, replacement `performance` and `cues` |
| `performance` | `format_version: 1`, `phrases`, `colour`. Use `"rules": {}` for the default performance rules. | Mood presets, rule weights, instrumental spans and per-player controls |
| `cues` | `format_version: 1`, `cues` | Fill the cue map when something needs a named time |

Each phrase gives a written `start`, `verse` and `mood`. For example, set `"colour": {"plain": [0.42, 0.32]}` in the performance and `"mood": "plain"` in each phrase. When adding a syllable or word override, use the written note position at its onset. See [performance settings](../knowledge/description/model.md#performance) and [score coordinates and units](../knowledge/description/coordinates.md) for exact positions and quantities.

A vocal cast member specifies `voice`, `accent` and the written `part`. An instrumental member specifies `instrument` and its written `part`. The arrangement can supply shared cast defaults. `lead` defaults to the first voice in the cast. The lead supplies the clock and sung words for cues. Member `sections` refer to names declared in the song descriptor.

Song file paths are relative to the song descriptor. Arrangement score, performance and cue paths are relative to the arrangement descriptor. Production references such as `"./song.json"` are relative to the production. A bare song, arrangement, singer, accent or instrument name uses [resource lookup](../knowledge/description/model.md#production-timeline).

A cue sheet can start with `{"format_version": 1, "cues": {}}`. A word cue such as `{"word": "home", "occurrence": 1, "edge": "onset"}` selects the first sung occurrence of “home”. Occurrences start at 1. Use `end` for the end of a word. A first-word onset can precede playback time zero when the consonant leads into the first beat. Use the word's end or a later onset if the cue must fall inside playback. See [cue selectors](../knowledge/description/coordinates.md#cues) for written positions, instrumental spans and elapsed seconds.

## Offline pronunciation edits

The editor uses one prosody format, version 5. An authored production can omit its performance or use only `{"format_version":1}`. An editor save describes changes to that production. It carries a stable `performance` identifier, a `name`, the `production` and a single SHA-256 `revision` covering the lead, roles, written scores and catalogues. An untouched save has no musical fields. Only edited lines appear in `lines` for the lead or in `cast` under the corresponding production and role for another singer. Omitted roles inherit their production. Reopen with the matching bundle.

The single-singer timing download includes the selected `score` instead of the bundle revision and performance identity. This lets a standalone editor open an unfamiliar score. It uses the same line edits and leaves out pronunciation and other roles. The Python reference accepts this timing subset.

Each line can carry timing and loudness in `syllables`, pronunciation in `articulation.syllables`, or both. Arrays follow written syllable order. A ruler `shift` is a signed integer in 12,000ths of the written span to the next syllable or line end. For example, `{"shift":1500}` delays entry by one eighth of that span. This scale represents halves, thirds, fifths and common subdivisions exactly. Omit a zero shift and leave out `level` to follow the performance. Keep an explicit cancellation where removing it would reinstate an inherited choice.

Use one object per syllable, with `{}` for inheritance. A word's first object can hold a `reading` such as `Càl-i-fór-nia`. The spelling and syllable count must match the assigned word. On validation the offline editor converts acute and grave stress marks into explicit syllable choices and discards the redundant reading. Conflicting marks block the edit. The first object can also set `word_emphasis`, using the same values as `emphasis`. A syllable’s own `emphasis` takes precedence, including an explicit `normal` value. Each object can also hold `stress`, `emphasis`, `connection` or `transition` as described in [sung words](../knowledge/performance/sung-words.md#audition-a-phrase). A reading applies to that occurrence only. The editor validates the complete import against the matching bundled score before replacing the current edits.

Each line can add an array of `articulation.mappings`. The original `syllables` arrays keep their written order and explicit values. Each mapping names one or two consecutive written anchors in `source`. For a join, supply a single lexical `reading`. For a split, supply a hyphenated `reading`, a `division` such as `[2,5]` and optionally two accent vowel sets in `targets`. For a boundary move, supply two anchors and a division. The division is a fraction of the whole written span. Set `set_aside` to true only after reviewing the displaced local pronunciation choices. Removing the mapping reactivates those choices. The document contains no undo history.

A syllable’s optional `delivery` object uses the [production settings](#sing-two-words-together-or-two-vowels-on-one-note) for `late_seconds`, `gain_db`, `join_next_as` and `vowel_pair`. The editor converts milliseconds to seconds and percentages to fractions. Omit a field to inherit it. Zero explicitly cancels a shift or gain. An empty `join_next_as` separates a pair and `single_vowel: true` removes an inherited vowel pair. Set a contraction on its first written word and leave the second empty. A moved onset on the timing ruler takes precedence over the shift for that syllable.

An optional `articulation.phrase` holds `tempo_percent` and `end_percent` (50–200 each) and `gain_db` (−24 to +12). Tempo scales the phrase including its internal rests. Final stretch scales the last syllable. Phrase gain adds to the syllable gain. A detailed start edit replaces the beat override at that position.

In `delivery`, `release_seconds` measures the signed deviation from the written end. The final pitch, at least 40 ms of vowel and closing consonants must fit before the next sound. Use `target` for one accent vowel set. A `vowel_pair` can include a fractional `width` centred on `turn`. Omit the width to inherit the transition. For a natural diphthong use `movement` with two increasing fractions such as `[0.35, 0.65]`.

## ABC 2.1 and the song lexicon

Use `X:`, `T:`, `M:`, `L:`, `Q:` and `K:` for the tune number, title, metre, default note length, tempo and key. Use `V:V name="Voice"` to name the voice and `[V:V]` to select it after the key. Add `w:` lyrics below their notes. Use one syllable per sung onset, a hyphen inside a multi-syllable word and an underscore for a continuation onto another note. Write a rest as `z` with its duration. Put dynamics such as `!mp!` at the notes they affect. See the [bundled ABC example](../../songs/row-home/score.abc) and [notation coverage](../knowledge/description/score-format.md). For MusicXML, give the cast the part name as exported.

The lexicon is text. Each line starts with a lower-case word followed by space-separated consonant phones and stressed lexical sets. Use `#` for comments. For example, `home HH GOAT1 M` uses the selected accent's GOAT vowel. Use one lexical set per syllable with stress `0`, `1` or `2`. The [Irish](../../accents/irish.json) and [Scouse](../../accents/scouse.json) profiles show the available vowel keys. Use ordinary English consonant phones such as `HH`, `M`, `S` and `TH`. The [Row Home lexicon](../../songs/row-home/lexicon.txt) shows a complete short example.

## Native score input

The native catalogue reads one UTF-8 ABC tune or a partwise MusicXML score. Export partwise MusicXML with numbered measures and positive integer divisions. Write each verse with its own lyric number. Preserve syllable boundaries, ties and extension marks when exporting. Each entry in a chord counts as a note, as do rests and grace notes. Repeats count once as written.

For a compressed `.mxl` file, use stored or DEFLATE compression. The container manifest must identify a single MusicXML score. A PDF with its own media type may accompany it. Keep the input and the uncompressed score within 16 MiB each, with at most 128 archive members and 32 MiB of declared contents overall. See [reader limits and notation](../knowledge/description/score-format.md#direct-musicxml-input).

## Native production input

The table above describes the complete inputs for Python rendering. For native checking, a song can start with just `score` and `lexicon`. Omit `cues` when nothing needs a cue. Omit `performance` or supply a file containing `{"format_version": 1}` for automatic interpretation. An explicit file must exist. An empty object is invalid. A sparse file can specify just the exceptions, for example `{"format_version": 1, "phrases": [{"start": "4:0", "tempo": {"final_stretch": 1}}]}`. The start must be a sung onset. Word and syllable settings must point to their own onsets within that phrase. A complete performance with colour, mood and verse but no rules retains explicit timing. A named instrumental section still needs a declaration.

### Native recording

`concert-native render PRODUCTION --build DIR` uses the same resources as native checking, including an optional `--resource-path DIR`. Supply a lead, optional [backing singers](#backing-singers) and one or more players of harp, guitar, [bowed strings](#bowed-strings), [low whistle](#low-whistle), [reed pipes](#reed-pipes) or [bodhrán](#frame-drum). Place a fitted `compiled.voice` beside each singer profile. Use constant-tempo ABC, authored or automatic phrasing, and a performed duration of 0.1 to 240 seconds. Use the wider production workflow for separate pronunciation guides.

Render the complete take in one command. Keep ties and slurs across bar lines, and write each pressure curve or step once. The mixer carries ringing strings, continuing breaths and room reflections across its internal boundaries. Include enough rest at the end of the score for the last sound to decay. The files end on the performance clock.

Memory use grows with duration and the number of dry tracks. A four-minute test with one singer, reed pipes and footfalls used about 504 MiB. Allow more for larger casts.

Set `mix.room` to false for direct sound. The default adds room reflections. Set `mix.stage_degrees.voice` and the relevant family angles (`harp`, `guitar`, `strings`, `whistle`, `other` for pipes and footfalls or `bodhran`) between −90 (left) and 90 (right). Each defaults to centre. A cast member’s own `stage_degrees` takes precedence. Placement, balance and room affect only the master.

Use `mix.band_db` to adjust instruments and footfalls together. The lead and backing singers keep their own levels. Use `mix.wet_db` to adjust early reflections and the reverb tail for all performers. It has no effect when the room is off. Both settings default to 0 dB. Negative numbers reduce the level. The mixer applies these adjustments before mastering.

Use named cues from the lead’s performed clock for a room change or fade. For example, these settings use two cues already defined in Row Home.

```json
{
  "mix": {
    "room_change": {"cue": "second-row", "offset_seconds": -0.5},
    "fade": ["second-row", "interlude"]
  }
}
```

- `room_change` adds two delayed copies of the lead and a longer reverb. The effect builds over 1.5 seconds and lasts to the end. The offset defaults to zero. A negative offset starts the change early. Turning the room off bypasses this effect.
- `fade` reduces the entire stereo mix smoothly from the first cue to silence at the second, including any reverb. The first cue must fall within the take and the second must follow it. The fade also works with the room off.

Inspect `structure.performed.cues` in the manifest for times in seconds. You can change which cues the mix uses and adjust the room offset during remix. Changing the cue definitions file requires a fresh recording.

Use a new directory with an existing parent. Concert writes 44.1 kHz 16-bit PCM files for the mono lead (`voice.wav`), each stereo backing singer and instrumentalist and stereo master (`mix.wav`). It writes `manifest.json` last and prints the same report. This extends the structure check with `audio` fields for frame count, sample rate, master channels, paths by role and mix settings. Keep the [build manifest](#native-build-manifest) with the WAVs.

The optional `--film` flag after `--build DIR` adds the written catalogue, actual lead phone spans by phrase, control rate (`cr`), pitch (`f0`, Hz) and level (`db`) to the render report. The film adapter accounts for the lead offset and uses the master’s duration. Remix preserves the film controls.

Use `--strict` after `--film` or directly after the build directory to require a feasible reading from every active singer. The runtime checks the gestures produced by the compiled voice. It does not search alternative readings.

### Native build manifest

Open `manifest.json` and look up a performer in `audio.stems`. Use that filename to find the track’s entry in `build.stage` and its SHA-256 digest in `build.files`. The digest covers the whole WAV including its header. The master has a digest too. A directory without the manifest is incomplete.

The `build` object uses version 1.

| Field | Contents |
| --- | --- |
| `resource_paths` | Absolute search directories in lookup order. |
| `descriptors` | SHA-256 digests of the original production and arrangement documents. Both can contain stage directions. |
| `inputs` | Lead, transposition, resolved resources and cast, including compiled voices, selections, timing, loudness and variation. `inputs.files` maps each distinct input path to its SHA-256 digest. |
| `order` | Stereo filenames in mixer order. The mono lead is separate. |
| `stage` | Actual angle in degrees, reflection position in metres and early and late sends. Gains and sends precede the adjustments in `audio.settings`. Stereo tracks include width, recording gain, playback gain and distance treatment. The lead has a loudness target. |
| `room`, `target_lufs` | Room switch and master loudness target. |

### Native remix

Edit the production’s `mix` settings or a cast member’s `stage_degrees`. Run `concert-native remix --build take` with the directory of a completed [native recording](#native-recording). Concert reads the original production using the saved search paths. It checks the recording inputs and every WAV, then replaces `mix.wav` and `manifest.json`. Dry tracks stay untouched. The command prints the updated manifest.

Keep the original resources and WAVs in place. If you want to edit the master elsewhere, work on a copy. A changed or missing recording, a changed score or a new interpretation requires a fresh render. This includes changes to a performer’s loudness target, even for a backing singer.

Python remix and export still require their own `production-build.json`.

### Native export

`concert-native export --build take --out take.flac` reads only `manifest.json` and `mix.wav` from a completed native take. It checks the master’s SHA-256 digest, WAV format and duration. Edits to the production take effect after you remix or render again.

The FLAC preserves every 16-bit stereo sample at 44.1 kHz. The command prints a JSON summary with the file size in bytes, frame count, sample rate, channel count, bit depth and FLAC’s MD5 checksum of the PCM.

Choose a separate `.flac` file. Concert creates missing parent directories and refuses symbolic links or directories as the destination. It writes and syncs a temporary file in the destination directory before replacing the previous export in one rename.

### Backing singers

Set `lead` to the lead singer’s cast name. To double the melody in Row Home, keep the existing cast and add this entry inside `cast`.

```json
"answer": {
  "part": "Voice",
  "voice": "tenor-2",
  "accent": "irish-performance",
  "offset_ms": 20,
  "level_lufs": -21,
  "stage_degrees": 65
}
```

For a harmony, select its written part instead. To give the singer independent phrasing, set their `performance` to a separate performance file. The lead sets the clock. The song’s performance still directs the instruments and footfalls.

The example places the singer on the right and delays their entry by 20 ms. Backing singers default to zero offset and −23 LUFS. Set the angle on the member or use `mix.stage_degrees.voice_answer`.

Look up each role in `manifest.json` under `audio.stems`. The example produces `stem_voice_answer.wav`. Each instrumental cast member also has a dry track, even when two play the same part. A bowed section within one member shares that track.

### Timing and loudness

For a native recording, set `offset_ms` and `level_lufs` independently on any cast entry. For example, to bring the lead in 20 ms late and the nylon guitarist in 40 ms early, use these entries inside `cast`.

```json
"lead": {"part": "Voice", "voice": "baritone", "accent": "irish-performance", "offset_ms": 20, "level_lufs": -20},
"nylon": {"part": "Harp", "instrument": "nylon-guitar", "offset_ms": -40, "level_lufs": -28}
```

Offsets default to zero. They move the performer’s sound on the shared clock. A lead offset also moves word cues. The bar positions and other performers stay put. Leave space for pickups and releases because the recording keeps its original duration.

`level_lufs` sets an integrated loudness target for the dry track, measured over the selected sections when specified. A less negative number is louder. Concert leaves peak headroom on disk when needed. The master still applies stage gain, dynamics and room sound. Omit the target to keep the instrument’s usual gain, the lead’s −3 dBFS peak and −18 LUFS mix target, or the backing singer’s −23 LUFS target.

### Seeded variation

In a native recording, add this field to any singer or instrumentalist in the cast.

```json
"variation": {"seed": 6103, "pitch_cents": 8, "timing_ms": 6}
```

Give doubles different integer seeds. The same seed repeats the same draws at the same written positions, even if you reorder the cast. Pitch and timing use independent draws. The spreads are standard deviations before timing limits. Use non-negative values up to 1,200 cents for pitch. Omitted values default to zero. A seed alone leaves the sound unchanged.

Singers vary each note and move inner syllable boundaries by at most a fifth of the shorter adjacent note. Phrase endpoints stay fixed. Players vary written attacks while keeping ties continuous and moving chord notes together before the roll or strum. Pipe reeds keep their tuning intervals. The bodhrán varies its skin resonance once per take and its timing per stroke. These changes combine with the player’s existing settings and leave the shared clock intact.

### Selecting sections

To have a backing singer and guitarist join only for the choruses, add a named selection to the song descriptor. This example uses the mood assigned to each phrase in the performance file.

```json
"sections": {
  "refrain": [{"mood": "chorus"}],
  "first-verse": [{"mood": "verse", "verse": 1}]
}
```

Add `"sections": ["refrain"]` inside each of the two cast entries. To include the first verse as well, use `["first-verse", "refrain"]`. Overlapping selections play once. Omit `sections` to perform throughout or use `[]` to sit out the entire take. The dry track keeps its full duration.

You can also select by phrase start. For example, `"opening": [["1:0", "5:0"]]` includes the first phrase and stops just before the phrase at bar five. Use `"5:0@end"` to include that phrase through its release. Both anchors must identify phrase starts.

Singers use their own phrases, including the lead. Instrumentalists use the lead’s phrase boundaries, even when the lead sits out. An attack at the start counts and one at the end belongs to the next section. Sound can ring on after the last selected attack. Breaths can precede an entry. Footfalls follow the song performance independently.

### Plucked ensemble

To add two guitarists to Row Home, copy its production beside the original and add these entries inside `cast`, keeping the lead and harp.

```json
{
  "steel": {"part": "Harp", "instrument": "acoustic-guitar", "stage_degrees": -35},
  "nylon": {"part": "Harp", "instrument": "nylon-guitar", "stage_degrees": 35}
}
```

Both guitarists follow the written Harp part and its note overrides. Each uses its own instrument profile and seat. To give a player different notes, set `part` to another voice in the arrangement ABC. A family angle in `mix.stage_degrees` applies to everyone in that family without an individual seat.

With one instrumentalist and default timing and loudness, the dry file is `stem_harp.wav`, `stem_guitar.wav`, `stem_strings.wav`, `stem_whistle.wav`, `stem_other.wav` for pipes or `stem_bodhran.wav`. With several, Concert includes the cast ID in each name, for example `stem_guitar_steel.wav`. Use `audio.stems` in the manifest to look up files by cast ID.

### Footfalls

Add `footfalls` to the shared performance file. This example puts a light step at the start and a heavier step 13 ms after the halfway point of the first quarter note.

```json
{
  "format_version": 1,
  "footfalls": [
    {"at_quarters": 0, "weight": 0.45},
    {"at_quarters": "1/2", "offset_seconds": 0.013, "weight": 0.8}
  ]
}
```

Measure `at_quarters` from the beginning of the score. Use a number or an exact fraction. The step follows performed tempo changes. Optional `offset_seconds` then moves it earlier (negative) or later (positive). Start with `weight` between 0 and 1. Steps alternate sides in list order. A zero weight keeps that foot’s place in the sequence.

The native renderer writes `stem_other.wav` once. A lone piper shares this file with the steps by default. With a non-zero offset in samples or a loudness target, the piper gets `stem_other_<cast ID>.wav` so the steps stay independent. With several instrumentalists the pipes always retain their own dry stem. For a separate effects track, look for `audio.stems.footfalls` in the manifest and keep the cast ID `footfalls` free. Set `mix.stage_degrees.other` to place the steps in the master.

### Reed pipes

Assign `{"part": "Pipes", "instrument": "reed-pipes"}` to a cast member. With `L:1/4`, this example sustains one drone for four quarter notes across two bars of 2/4. The tie keeps the reeds sounding without a second attack.

```abc
V:P name="Pipes"
K:C
[V:P] !mf![C,CG]2- | [C,CG]2 |]
```

By default, pressure rises from zero to the written dynamic a quarter of the way through the drone and falls to zero at the end. To move the peak to the middle, use this performance file.

```json
{
  "format_version": 1,
  "players": {
    "Pipes": {
      "overrides": {
        "1:0:48": {
          "controls": {
            "seed": 17,
            "peak": 0.85,
            "shape_quarters": [[1, 0.7], [2, 1], [3, 0.2], [4, 0]]
          }
        }
      }
    }
  }
}
```

Key the override by the first written note in the chord. It controls the whole drone. Each pair gives a quarter-note offset from the written attack and a fraction of `peak`. Pressure starts at zero at the performed onset. Use strictly increasing times after the performed onset. Set `peak` and each pressure level between 0 and 1. Concert interpolates between points and holds the last value, so end at zero for a release. The player’s `seed` defaults to zero and advances once per chord. A note seed applies to that chord alone.

The [profile](../../instruments/reed-pipes/model.json) assigns four reeds to three pitches. Each `voices` row gives the pitch index (lowest is 0), detuning in semitones and linear gain. Two reeds sound the highest pitch 3.5 cents apart. For a thinner sound, copy the profile and remove one of those rows. Use `mix.stage_degrees.other` to position the pipes. Their distant stage setting keeps the direct sound at 30% even with the room disabled.

### Low whistle

Assign `{"part": "Whistle", "instrument": "low-whistle"}` to a cast member. The supplied instrument plays one line at a time, from MIDI 60 to 88. The following bar uses quarter notes in 4/4. The player tongues D, fingers E on the same breath, rests and tongues G.

```abc
V:W name="Whistle"
K:C
[V:W] !mf!(D E) z G |]
```

For a slide into D, a brief cut on E and a fresh breath on G, use this performance file.

```json
{
  "format_version": 1,
  "players": {
    "Whistle": {
      "phrases": {"1:3": {}},
      "overrides": {
        "1:0:62": {"controls": {"b": [0.4, 0.58, 0.58], "slide": -70, "st": 0.16}},
        "1:1:64": {"controls": {"cut": 2}},
        "1:3:67": {"controls": {"rel": 0.07}}
      }
    }
  }
}
```

A phrase starts on a written attack at `bar:quarter`. Append the written MIDI pitch for a note override. A tie continues one note. Use `start` and `end` for the same timing corrections as [plucked strings](#plucked-strings).

The three values in `b` are breath pressure at the start, middle and end, each from 0 to 1. Without them, written dynamics shape the breath. Set `tongue` to override the slur reading. A `slide` starts the specified number of cents above or below the pitch and lasts `st` seconds. A `cut` shifts the opening 42 ms by the specified number of semitones. Set `vib` to zero to remove vibrato or adjust its strength from the default 1.8. Set `rel` in seconds for the release.

To adjust the whole instrument, copy its profile and change `tuning_cents`. Both tuning and production transposition affect the sounding pitch. The written override keys stay the same.

### Frame drum

Assign `{"part": "Drum", "instrument": "bodhran"}` to a cast member. Put the voice declaration before the key in the arrangement ABC. With quarter notes as the unit in 4/4, this bar gives an accented open hit, a rest and two hand-damped strokes.

```abc
V:D name="Drum" clef=perc stafflines=1
K:C
[V:D] !mf!!accent!C z .C .C |]
```

The C marks a strike. Transposing the song leaves the drum unchanged. A tie continues the same stroke. Dynamics carry forward, while `!accent!` and the staccato dot affect only the marked hit. For a player 10 ms behind the beat, set `"players": {"Drum": {"lay_back_seconds": 0.01}}` in the performance.

The supplied profile sets `resonance_hz` to 135. To hear another drum on the same part, save `{"family": "bodhran", "resonance_hz": 175}` beside the production and use its JSON filename as the instrument. The highest drumhead mode must stay below half the sample rate even with hand pressure and stroke variation.

### Bowed strings

Assign `fiddle`, `viola`, `cello` or `double-bass` to a cast member. Give each player a single arco line in the arrangement ABC. Write sounding pitches, including for the double bass. These two bars in C use quarter notes in 4/4.

```abc
v(C D) uE .F | "^pizz."G A "^arco."vG2 |]
```

The first two notes share a downstroke. E takes an upstroke and F is short. The player plucks G and A, then bows the final G. The technique persists until the next change. Use `!open!` to suppress vibrato on an open string. Both techniques use the same [body and scale](README.md#author-and-audition-a-bowed-string-instrument).

To play the example as a section, name the written part `Strings` and add this to the performance file. Three musicians start together. One plays the two plucks and the full section returns on the last G.

```json
{
  "format_version": 1,
  "players": {
    "Strings": {
      "players": 3,
      "seed": 17,
      "phrases": {
        "2:0": {"players": 1, "gain": 0.8},
        "2:2": {"order": 2}
      },
      "overrides": {
        "1:0:60": {"controls": {"dyn": [0.25, 0.55, 0.4], "att": 0.04}}
      }
    }
  }
}
```

Each phrase begins on a written attack at `bar:quarter` and starts a fresh bow. Set `players` from 1 to 16 (default 1) and linear `gain` from zero upwards (default 1). Omitted values revert to the part settings. Use `order` to fix the phrase’s random sequence when editing earlier phrases. It defaults to the phrase index, counting from zero.

Each musician varies timing, intonation and bow motion independently. Reusing the same `seed` repeats the take. A section defaults to 12 ms onset spread and 18 ms duration spread. Set `timing_spread_seconds` to zero to align attacks and durations. A solo has no timing spread by default. The musicians spread around the part’s `seat` (`B`, `T`, `A` or `S`, centred if omitted) on one dry stem. Use `stage_degrees` to place it in the mix.

Key note overrides by `bar:quarter:MIDI`. In `controls`, `dyn` gives starting, middle and ending levels. Set `att` and `rel` in seconds, `vib` in cents and `port` for the minimum pitch transition in seconds under a slur. Use `bow` −1 for down or 1 for up. The switches `slur`, `open_string` and `pizzicato` apply to that attack only.

### Plucked strings

Choose [lever-harp](../../instruments/lever-harp/model.json), [acoustic-guitar](../../instruments/acoustic-guitar/model.json) for steel strings or [nylon-guitar](../../instruments/nylon-guitar/model.json) for a softer attack. Both guitars use the same stage key and stem name. Use the native renderer to hear this difference. The older Python renderer uses fixed guitar settings.

On guitar, `v!arpeggio![CEG]` strums upwards in pitch. The upstroke `u!arpeggio!.[CEG]` starts on the highest string and the dot shortens the ringing time to 40%. A tie carries the original attack across the join. Under `players` use the written part name. Set `lay_back_seconds` to delay the player and `strum_spread_seconds` to change the gap between strings (default 0.018 seconds). Harp rolls use `roll_spread_seconds` (default 0.055 seconds).

In the performance file, address each attack by bar, quarter-note offset within the bar and written MIDI pitch. Use the first note of a tie. Transposition leaves these addresses unchanged. This example makes the low C of Row Home’s opening roll a short harmonic.

```json
{
  "format_version": 1,
  "players": {
    "Harp": {
      "roll_centre": 0.5,
      "overrides": {
        "1:0:48": {
          "start": {"offset_quarters": 0.25, "offset_seconds": 0.02},
          "kind": "harm", "ring_seconds": 0.2, "final_velocity": 0.6
        }
      }
    }
  }
}
```

The native renderer moves `start` or `end` on the score clock before adding the seconds offset. Here the low C moves a quarter of a beat at quarter-note tempo plus 20 ms, before roll timing. A harp `roll_centre` of 0 puts the first string on the beat and 0.5 centres the roll. Set `kind` to `pluck` for a normal attack. A note’s `ring_seconds` takes precedence over the player’s setting. Either replaces the duration from the written guitar release, an explicit end or the harp register. Use a positive duration up to 16 seconds. Harp damping can still shorten the ring. Set `damp_pitch_classes` to pitch classes (C = 0) for extra damping across octaves near a semitone clash.

Use `velocity` before seeded variation or `final_velocity` afterwards. The renderer limits the result to 0.08–0.95 for harp and 0.08–1 for guitar. Set `order` to change which attack receives each random draw, counting from zero across the part. The chord keeps its written roll direction.

The native instrument profile sets `pluck.position` as a fraction of vibrating length from the bridge, greater than zero and below 0.5. Set `spread` to zero for a fixed pick position. Positive `release_scale` and `decay_scale` multiply the release width and decay times. The harp lists `sympathetic_strings` as MIDI pitches. Its `body.modes` rows give frequency in Hz, quality factor, left gain and right gain. Its filters use frequency in Hz and quality factor. The board, direct and sympathetic signals have separate gains. Under `register`, use ascending MIDI pitch and value pairs for `decay_seconds`, `treble_seconds` and `stiffness`. The renderer interpolates between pitches. The three ring times apply below the split, from the split upwards and to harmonics respectively.

 The guitar uses `body.modes` rows of frequency in Hz, quality factor and gain. Its direct path uses the two cutoffs in `direct_hz` and a `direct_gain`. The two `channels` gains place the result in the stereo stem.

### Inspect the written clock

Run `concert-native check --structure songs/row-home/production.json` to include `structure` in the JSON check report. The lead sets the tempo and the length of the score for the cast. Row Home lasts 15 quarter notes at 90 quarter notes per minute. The voice enters at quarter 3. The interlude starts at quarter 6 (four seconds), the singer returns at quarter 9 and the ending runs from quarter 12 to 15.

Each voice lists phrase starts and gaps in singing. Gap pairs give the start and exclusive end in quarter notes from zero. Exact positions are strings such as `"5/2"`. The tempo map and total seconds describe the score before expressive timing. Named sections have written start positions. Cues and song selectors retain their definitions, including references that need a performance to determine their final time.

Concert keeps a list with a mood and verse on every phrase intact. With sparse settings it retains supplied starts and adds starts at the first word, after gaps between words, after breath marks and fermatas, and after strong punctuation. For continuous singing without any internal breaks, the start of an ABC lyric line can also start a phrase if it begins a new word. A held syllable continues across its assigned notes. A gap alone never supplies a section name. An instrumental section or a named range can refer to an inferred phrase start. Selectors that depend on a named mood or verse still need matching directions.

For uninterrupted singing Concert looks for a whole word after at least eight quarter notes, preferring pairs of bars with the same opening beat. A pickup can shift by half a quarter note. After twelve quarter notes the next word can start a phrase on any beat. These extra divisions leave at least four quarter notes before the next break and add no rests. Supply a complete phrase list to keep a different grouping.

### Inspect the performed clock

In the same report, `structure.performed.seconds` gives the lead duration after expressive timing. The entries in `structure.performed.cues` give times in seconds. A word cue uses the planned first syllable onset or last syllable end. Compare `structure.performed.acoustic_cues` for the first and last phone boundaries used in the audition. For example, the second “row” in Row Home starts its consonant at 2.5801 seconds and reaches the beat at about 2.667 seconds. Score, elapsed and section cues keep their original times. Each event also has `acoustic_start` and `acoustic_end` in seconds on the production clock. These exclude the preview padding, breath and decay.

Open `structure.voices.<name>.events` to see what each singer sings. Each syllable refers to a zero-based phrase in `phrases` and `expression`. Its notes follow the lead clock, including tempo changes and the singer’s offset. A local delay changes the syllable onset independently. In the Wild Rover ensemble the three supporting voices retain the complete phrase list but have events only in the refrains.

Read `phones.stress` for the lexical value and `articulation.stress` for the effective stress. Guide fields inherit in order from word, accent, occurrence and accent-specific occurrence. Moving the primary stress clears the previous primary. In Liverpool, the third syllable of “California” belongs to the whole word and remains distinct from standalone “for”.

### Sing two words together or two vowels on one note

In a performance phrase, use the `syllables` entry at the written start of the sound. The native planner, solo audition and bundled editor use these controls. The earlier Python renderer does not reproduce the full reading.

- `join_next_as` uses a one-syllable lexicon entry for two adjacent one-syllable words in the same phrase. The second must have no local settings. Both pitches remain. The event records `sung_as` and the `joined` source word. A cue for either word refers to the shared sound.
- `late_seconds` can be negative. An early onset shortens the preceding pitch without deleting it. The score coordinates and written note spans remain available.
- `gain_db` adds between −24 and +12 dB to that syllable’s melodic emphasis. A value of zero leaves it unchanged.
- `vowel_pair` selects two single vowel targets in the singer’s accent. The `turn` fraction divides the available vowel time after consonants. Allow at least 40 ms for each target. Both follow one pitch contour.

For example, [Liverpool](../../songs/leaving-of-liverpool/performance.json) uses these settings across bars 7 and 8.

```json
{
  "7:1/2": {"join_next_as": "i'm", "late_seconds": -0.095},
  "7:5/2": {"late_seconds": -0.49, "gain_db": 2.5},
  "8:3": {"vowel_pair": {"from": "FLEECE", "to": "PALM", "turn": 0.43}}
}
```

Inspect the event’s `segments` for the actual phone order and times. Each `t0` and `t1` is in seconds on the production clock. The `syl` index counts sung syllables within this phrase after any joins.

### Inspect the interpretation

In the native `--structure` report, look under `structure.voices` for the singer and open `expression`. Each line gives its mood, voice colour, pitch-dependent gain and dynamic arc. The six arc entries are the starting level, peak level, ending level, position of the peak, scoop and fall. Each syllable records its written position and duration in quarter notes, stretch factor, melodic emphasis in dB and any local choices. A null delay or vibrato setting leaves the decision to the singer.

For example, this sparse performance lets the singer slow down at the end of the first line of *Row Home*. The second line keeps its written final duration and the middle word falls exactly on its beat.

```json
{
  "format_version": 1,
  "phrases": [{
    "start": "4:0",
    "tempo": {"final_stretch": 1},
    "syllables": {"4:1": {"late_seconds": 0}}
  }]
}
```

Remove either field to inherit again. A performance-wide rule weight can be overridden by the mood preset. A phrase can supply individual arc fields and a colour, and a syllable can override the phrase’s quiet vibrato. A direct editor onset or dynamic edit takes priority. The written clock at the top of the report stays unchanged.

For an optional pronunciation guide, add `"pronunciation_guide": "guide.json"` to the song. This [guide](../../crates/cli/src/check/guide.schema.json) checks one occurrence in *The Leaving of Liverpool*.

```json
{
  "format_version": 1,
  "readings": [
    {
      "word": "California",
      "accent": "scouse",
      "occurrence": 1,
      "reading": "Càl-i-fór-nia",
      "connection": [null, null, null, "glide"]
    }
  ]
}
```

Match whole words in score order within each cast part. Occurrences start at 1. Omit the occurrence for all matches or the accent for all singers. The accent is the filename without its extension. An occurrence takes priority over a general word choice and an accent-specific entry takes priority within that scope. For an alternative lexicon entry give its key in `pronunciation`. The selected entry, hyphenated reading and score must agree on syllable count. A held note adds no syllable.

Spell the word with hyphens between syllables. Acute and grave marks in the reading indicate primary and secondary stress. Mark at most one primary stress. Leave a vowel unmarked to inherit. The optional `stress` array accepts `"primary"`, `"secondary"`, `"unstressed"` or `null` per syllable. The `connection` array accepts `"glide"`, `"separate"` or `null`. Null inherits. Native checking validates the guide without changing the lyric or producing audio. Keep these additions out of Python render inputs.

## Check report

| Field | Meaning |
| --- | --- |
| `format_version` | Report structure version, currently `1` |
| `production` | Absolute path of the definition |
| `ok` | True if the report contains no errors |
| `lead` | Resolved lead cast ID, or null when unavailable |
| `resources` | Absolute paths of the resolved descriptors, scores, interpretations, cues, lexicon and lead resources |
| `cast` | By cast ID, written part and resolved performer inputs, with sections when specified |
| `diagnostics` | Findings in check order, including any advisories found before an error |

Each finding includes `severity` (`error` or `advisory`), `code`, `message` and `file`. A score finding has `part` and `position` in written `bar:offset` notation. A document finding has `field`, a JSON Pointer. The empty pointer refers to the file as a whole. Use `code` for automation and `message` for an author. If loading fails before resolution, the resource and cast maps can be empty. Fix the reported input error and run the check again.
