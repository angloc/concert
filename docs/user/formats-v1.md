# Song authoring formats, version 1

Use [the JSON Schema](../../src/concert/performance/authored-v1.schema.json) with Draft 2020-12. Select the matching definition with a fragment such as `#/$defs/production`. The schema covers the documents that make up a song production. Reference existing singer, accent and instrument profiles by name or path. See the [description model](../knowledge/description/model.md#entities) for those resources.

| Schema definition | Fields for a first take | Optional additions |
| --- | --- | --- |
| `production` | `format_version: 1`, `song`, `cast` | `lead`, `arrangement`, `transpose_semitones`, `mix` |
| `song` | `score`, `lexicon`, `performance`, `cues` | `format_version: 1`, named `sections` |
| `arrangement` | `score` for instrumental parts, `vocal_score` for separately written backing parts | `format_version: 1`, `song`, `cast` defaults, replacement `performance` and `cues` |
| `performance` | `format_version: 1`, `phrases`, `colour`. Use `"rules": {}` for the default performance rules. | Mood presets, rule weights, instrumental spans and per-player controls |
| `cues` | `format_version: 1`, `cues` | Fill the cue map when something needs a named time |

Each phrase gives a written `start`, `verse` and `mood`. For example, set `"colour": {"plain": [0.42, 0.32]}` in the performance and `"mood": "plain"` in each phrase. When adding a syllable or word override, use the written note position at its onset. See [performance settings](../knowledge/description/model.md#performance) and [score coordinates and units](../knowledge/description/coordinates.md) for exact positions, quantities and legacy inputs.

A vocal cast member specifies `voice`, `accent` and the written `part`. An instrumental member specifies `instrument` and its written `part`. The arrangement can supply shared cast defaults. `lead` defaults to the first voice in the cast. The lead supplies the clock and sung words for cues. Member `sections` refer to names declared in the song descriptor.

Song file paths are relative to the song descriptor. Arrangement score, performance and cue paths are relative to the arrangement descriptor. Production references such as `"./song.json"` are relative to the production. A bare song, arrangement, singer, accent or instrument name uses [resource lookup](../knowledge/description/model.md#production-timeline).

A cue sheet can start with `{"format_version": 1, "cues": {}}`. A word cue such as `{"word": "home", "occurrence": 1, "edge": "onset"}` selects the first sung occurrence of “home”. Occurrences start at 1. Use `end` for the end of a word. A first-word onset can precede playback time zero when the consonant leads into the first beat. Use the word's end or a later onset if the cue must fall inside playback. See [cue selectors](../knowledge/description/coordinates.md#cues) for written positions, instrumental spans and elapsed seconds.

## ABC 2.1 and the song lexicon

Use `X:`, `T:`, `M:`, `L:`, `Q:` and `K:` for the tune number, title, metre, default note length, tempo and key. Use `V:V name="Voice"` to name the voice and `[V:V]` to select it after the key. Add `w:` lyrics below their notes. Use one syllable per sung onset, a hyphen inside a multi-syllable word and an underscore for a continuation onto another note. Write a rest as `z` with its duration. Put dynamics such as `!mp!` at the notes they affect. See the [bundled ABC example](../../songs/row-home/score.abc) and [notation coverage](../knowledge/description/score-format.md). For MusicXML, give the cast the part name as exported.

The lexicon is text. Each line starts with a lower-case word followed by space-separated consonant phones and stressed lexical sets. Use `#` for comments. For example, `home HH GOAT1 M` uses the selected accent's GOAT vowel. Use one lexical set per syllable with stress `0`, `1` or `2`. The [Irish](../../accents/irish.json) and [Scouse](../../accents/scouse.json) profiles show the available vowel keys. Use ordinary English consonant phones such as `HH`, `M`, `S` and `TH`. The [Row Home lexicon](../../songs/row-home/lexicon.txt) shows a complete short example.

## Native score input

The native catalogue reads one UTF-8 ABC tune or a partwise MusicXML score. Export partwise MusicXML with numbered measures and positive integer divisions. Write each verse with its own lyric number. Preserve syllable boundaries, ties and extension marks when exporting. Each entry in a chord counts as a note, as do rests and grace notes. Repeats count once as written.

For a compressed `.mxl` file, use stored or DEFLATE compression. The container manifest must identify a single MusicXML score. A PDF with its own media type may accompany it. Keep the input and the uncompressed score within 16 MiB each, with at most 128 archive members and 32 MiB of declared contents overall. See [reader limits and notation](../knowledge/description/score-format.md#direct-musicxml-input).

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
