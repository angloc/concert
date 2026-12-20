---
type: evidence
title: Score format evidence
description: The ABC and MusicXML round trip of Danny Boy - method, what survived, what was lost and why; read before changing how scores are read or written.
---

# Score format evidence

## Method

Danny Boy was written out as ABC 2.1 from the current data: the melody, syllables and chord table from `src/concert/performance/score.py`, and the harp part from `src/concert/band/arrange.py`. The harp's times in seconds were mapped back to metric time through the singer's own clock and rounded to sixteenths. Dynamics and hairpins came from each line's loudness range, breath marks from each line's breath, and a fermata on the last note. The file had four voices: voice with words, harp on two staves, and a chord line on invisible rests. It held 180 sung notes, 401 harp notes, 14 harp harmonics and 64 chord symbols, and was 5.5 KB.

Each reading was compared with the source data note by note.

## Results

| Path | Outcome |
| --- | --- |
| music21's ABC reader | pitches and timings exact; every lyric dropped, even in a one-voice test; dynamics, breath marks, fermatas and harmonics dropped; voices with names merged silently into one part; the invisible rest `x` read as the note C |
| abc2xml to MusicXML, read by music21 | all 180 notes exact in pitch, onset and duration; every syllable on its note, with punctuation; all 16 dynamics, 13 hairpins, 14 breath marks and the fermata; all 401 harp notes and 14 harmonics; tempo, key and metre; 62 of 64 chord symbols |
| then MusicXML to ABC to MusicXML | the same result again |

The MusicXML file was 242 KB, about 44 times the ABC.

## What was lost

- **Chord qualities.** abc2xml dropped `Ebadd9` and `F6/9`, and reduced `C7b9` and `Cmaj7#11` to plain dominant and major-seventh chords. music21's chord-symbol parser cannot read `6/9`. See [decision 0017](../../decisions/0017-chord-symbols.md).
- **Performance detail in the harp.** Rounding to sixteenths removed the harp's lay-back, random timing spread and roll spreads, and notation has no place for its per-note velocities or ring limits. These belong to a player model, not to the score.

## Errors a writer makes

Two errors in the generated ABC were caught by the comparison, and both are errors an AI writer will make:

- An accidental lasts to the end of the bar. After a natural, a later note in the same bar needed its flat restated.
- Under abc2xml a tied note takes a syllable of its own, so the tie's continuation needs `_` in the words.

The score check is meant to catch errors of this kind.

## Other findings

- The spike copied the same legacy chord table into both verses. Its labels differ in places from the played accompaniment. The production score describes the existing arrangement, with a chord line checked against each verse’s own parts ([decision 0028](../../decisions/0028-danny-boy-performing-edition.md)).
- Lines 7 and 15 have rubato written into the note lengths: dotted sixteenths, and notes that cross the barline. See [open questions](../open-questions.md).
- Research on language models and music mostly uses ABC, and also reports that models make rhythm and format errors in it.

## Native reader comparison

The [reproduction procedure](../../../benchmarks/score-readers/README.md) uses Concert at `1eca1b11920ca6390987c85dd1bf8ce778ee7afd` as the Python reference, Rust 1.91.1 and the isolated benchmark lock file. The [observations](../../../benchmarks/score-readers/expected.txt) distinguish musical comparisons from syntax checks. The isolated lock file records the versions used in the experiment.

The corpus contains all 23 bundled ABC files, a jig from Ryan's Mammoth Collection, two new ABC controls and 12 independent XML or MXL scores. The latter include nine LilyPond test cases and Bach BWV 66.6 from the locked music21 10.5.2 installation. Each of the 26 ABC scores also supplies an XML export and an MXL archive. Re-reading those exports tests preservation. It cannot establish that the original conversion was correct.

The independently written duet uses different divisions for the two parts. Both source formats agree on their named parts, pitches, rests, tie, syllable text, written timing, chord, metre, tempo and dynamic. That check ignores generated part IDs, key defaults and empty lyric continuations. The offsets fixture checks a one-third pickup, a chord, a change of divisions, two staves, cursor movements and a negative direction offset. Its dynamic falls at `12a#1:2/3`. The following measure starts at `12a#2:0`.

| Reader | Observation | Interpretation |
| --- | --- | --- |
| Concert vocal reader | 19 of 35 named parts matched on bar, beat, duration, MIDI pitch or rest and outgoing tie. It rejected the remaining 16. The separate thirds control differed on exact timing. | Reuse the supported notation rules. The current float clock and selected-voice interface cannot define the general model. |
| abc-parser 0.4.0 | All 26 files parsed as single tunes. Rewriting and rereading matched 24. The Wild Rover lead and choir changed bars and notes. The writer emitted `D/1` for `D3/4`. | The writer defect alone does not disqualify the reader. Separately, the parser stores lengths as f32. Substituting `C100000000/300000001` for `C1/3` produced equal syntax trees. The original fraction cannot always be recovered. |
| musicxml 1.1.2 | All 12 independent examples survived a round trip. Among 23 bundled XML exports, three matched verbatim at model level and 19 differed only in numeric tempo spelling. Danny Boy lost all 14 breath marks. The compressed Wild Rover arrangement and the generated compressed duet returned errors. | Retain the written notation until each element has been interpreted. The experiment did not isolate whether the breath marks disappeared on input or output. |
| roxmltree 0.21.3 | Element order and range delimiters matched on 54 of 64 inputs by default. The ten external files with a document type declaration passed when DTD parsing was enabled. | A tree is viable if the importer handles declarations explicitly. |
| quick-xml 0.42.0 | The streaming reader matched the element sequence and opening tag range delimiters on all 64 inputs. | It exposes positions for diagnostics. Concert must interpret attributes, lyrics, marks, harmony and the measure cursor and validate the document. |

Both low-level readers used zip 8.6.0 with the Rust DEFLATE backend and roxmltree for the archive manifest. The release Wasm probe loaded without imports and counted all 165 note elements in the original compressed Bach file. With zip 9.10.0 selected, the release module requested four wasm-bindgen imports. The editor instantiates Wasm without that support. This test used Node to instantiate the module and did not measure browser playback.

The [proposed reader decision](../../decisions/0036-native-score-readers.md) describes how to use these results. Score export remains an independent requirement.

## Direct ABC input

The engine's [`read_abc(source, text)`](../../../crates/engine/src/score/abc/) reads one UTF-8 tune from memory. The source name identifies diagnostics and byte ranges. It never opens includes. This is the subset used to compare readers under [decision 0036](../../decisions/0036-native-score-readers.md).

- End the header with a major or minor key. Use numeric metre, a fractional unit length and an integer tempo. Declare named voices before the key and select each at the start of a line with `[V:id]` or a separate `V:id` field. Each voice becomes a part with its own clock. The original ID survives.
- Notes allow octave shifts, accidentals, exact length factors and ties. Use `z` for a rest and `x` for a hidden rest. Square brackets group simultaneous pitches of equal duration. Write the length and tie after the closing bracket. Percussion voices retain unpitched events.
- Quoted [harmony](../../../crates/engine/src/score/harmony.rs) keeps the symbol, bass and altered chord degrees as pitch classes. Dynamics, hairpins, slurs, bowing, articulations and breath marks keep their written positions.
- Each `w:` line below the same music supplies a verse. A hyphen joins syllables, `\-` prints a hyphen, `~` joins text on one note, `_` extends a syllable, `*` skips a note and `|` advances to a bar boundary. Rests consume no syllables. Accented letters stay intact. Word boundaries and held syllables can cross music lines.

The reader rejects unsupported musical tokens, including repeats, broken rhythms, tuplet prefixes and inline key changes. Write explicit fractional lengths for thirds. It reports the source and line for parsing errors. Final checks catch unfinished ties, hairpins, slurs and words.

### Bundled ABC comparison

For the 23 bundled files at `03f53c5`, a direct comparison with Python's `read_score` matched all 35 named parts in order. The comparison used the part name and written anchor, then checked the following fields in document order within each category.

| Events | Count | Fields compared |
| --- | ---: | --- |
| Notes and rests | 6,479 | Exact duration, MIDI pitch or rest or unpitched status, outgoing tie |
| Lyrics | 1,699 | Verse, text, syllable boundary and extension |
| Dynamics | 488 | Dynamic value |
| Harmony | 160 | Symbol, root, bass and set of pitch classes |

The [score tests](../../../crates/engine/tests/score.rs) check the full duet against the captured Python model, every bundled part name, Wild Rover fractions, all 14 Danny Boy breath marks and the independent thirds control. The counts above describe the comparison run. They do not establish export parity or full ABC support.

## Direct MusicXML input

The [reader](../../../crates/engine/src/score/musicxml/) accepts UTF-8 partwise MusicXML with one declared ID per part. It preserves document order, printed measure labels, implicit pickups, staff and voice, exact pitches and [cursor positions](coordinates.md), chords, rests and hidden notes. It keeps numbered verses, syllable boundaries, explicit extensions, ties, breath marks, slurs, hairpins, playing techniques, dynamics, tempo and harmony. A grace note has zero written duration. A repeat is a mark at a written boundary. The reader does not expand repeats or reproduce page layout.

Use positive integer divisions and durations and integer direction offsets. Unsupported input includes timewise scores, transposition instructions, ornaments, multiple text elements in one lyric and unsupported direction types. The reader reports the source, part and measure for errors within a measure. Byte ranges for MXL refer to the named uncompressed member. The XML parser never loads external resources. It rejects internal DTD subsets and limits the score to 500,000 nodes.

The [archive reader](../../../crates/engine/src/score/musicxml/archive.rs) reads only `META-INF/container.xml` and its one declared MusicXML rootfile. It accepts stored and DEFLATE entries. It checks the [input and archive limits](../../user/formats-v1.md#native-score-input), limits paths to 1,024 bytes and the manifest to 64 KiB and 4,096 nodes, and checks the size and CRC of each decoded member. It rejects ambiguous paths, duplicate names, overlapping data, encryption and inconsistent local headers. It never extracts to disk.

### MusicXML comparisons

The [corpus](#native-reader-comparison) includes both a plain and a compressed export for each ABC source. Across 64 inputs, comparison with the Python reader at `71492c6` matched 13,415 note entries by part, anchor, duration, pitch or rest and outgoing tie, 3,442 lyric entries by verse, text, boundary and extension, 323 harmonies by symbol, root, bass and pitch classes, and 4,549 marks by kind, value, position, staff and end. Each Danny Boy lead export kept all 14 breath marks. The Rust reader also retained three repeat signs in each export of the jig. These are written-score checks. Export fidelity and performance interpretation require separate comparisons.

The [catalogue verification](../production-parity.md#authored-requests) uses the Wasm embedded in the offline editor. The editor interface still opens prosody documents. A catalogue request does not select an instrument or synthesise the score.

With the pinned Rust toolchain and build tag `v0.0.0`, the release Wasm grew from 981,577 to 1,482,350 bytes. The self-contained editor grew from 805,103 to 1,024,783 bytes. The module required no imports. In a separate Chromium 158 run with networking disabled, the embedded module returned the same catalogue as the native command for all 64 XML and MXL inputs and all 23 bundled ABC scores.
