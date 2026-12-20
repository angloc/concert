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

The [reproduction procedure](../../../benchmarks/score-readers/README.md) uses Concert at `1eca1b11920ca6390987c85dd1bf8ce778ee7afd` as the Python reference, Rust 1.91.1 and the isolated benchmark lock file. The [observations](../../../benchmarks/score-readers/expected.txt) distinguish musical comparisons from syntax checks. These are experimental dependencies only.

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
