---
type: architecture
title: Description model
description: The approved design for describing productions, songs, arrangements, performances, singers and instruments as data with minimal redundancy, and how the description reaches the engine; not yet built.
---

# Description model

Score import and export are built. The production and performance descriptions are the approved design, with remaining work in [PROJECT_PLAN.md](../../../PROJECT_PLAN.md).

## Aim

Each thing that varies between renders is described once, as data, at the weight of ordinary musical notation. A song is marked-up words and a tune, plus zero or more instrumental scores. Nothing in a song file is there only because the engine needs it. The engine, voice, band and mix stay song-neutral ([decision 0007](../../decisions/0007-songs-and-singers-in-folders.md)).

Today the song, its interpretation and its arrangement are Python code: the tune, syllables, phones, chords and moods in `src/concert/performance/score.py`; the interpretation tables in `src/concert/performance/perform.py`; the personas in `src/concert/voice/persona.py`; the arrangement in `src/concert/band/arrange.py`. The engine is mostly song-neutral; this description layer is what is missing.

## Entities

| Entity | Holds | Form |
| --- | --- | --- |
| Production | shared timeline and one or both of an audio script and a video script | a top-level definition, initially in the song folder |
| Audio script | references to the score, arrangement, performance, singer profiles and mix settings | inputs selected by the production |
| Song | tune, words set under the notes, chord line; lexicon entries for words the shared lexicon lacks | a score in ABC or MusicXML, in `songs/<name>/` |
| Arrangement | the instrumental parts | scores in the same formats, in `songs/<name>/` |
| Performance | casting (singer, accent, instruments), key, personas over spans, tempo map, rule weights, mood presets, overrides, player parameters, mix | a data file in `songs/<name>/`, anchored to score positions |
| Singer | measurable quantities of a voice; personas as presets over it | `singers/<name>/` ([singer profile](../singer-profile.md)) |
| Accent | lexical sets to phones, consonant rewrites, permissions | `accents/<name>/` (built) |
| Instrument | one instance of an instrument family: strings, body, tuning | data in `instruments/<name>/`; each family stays code |

A word's phones come only from the lexicon through the accent. The score holds no phones.

## Score

Scores are written in ABC 2.1 by an AI, or arrive as MusicXML from a notation program. ABC is read through abc2xml into MusicXML, and MusicXML is read with music21, into one score model in metric time ([decision 0016](../../decisions/0016-score-format.md)). Chord symbols are kept as written and parsed by the project ([decision 0017](../../decisions/0017-chord-symbols.md)). The evidence is in [score format evidence](score-format.md).

Positions in the score are named by part, bar and beat, or by syllable index in the words. Overrides and persona spans use these anchors, never times or line-and-word keys.

## Production timeline

The production definition and its audio script are not yet built (I14). The audio script will select the musical inputs. The current build writes a mix and a resolved timeline. The existing Danny Boy page uses that audio and timing through its film adapter. A future video script can describe shots, cast, action and transitions, and a video-only production can use elapsed time. The video script format is deferred. [Decision 0024](../../decisions/0024-production-timeline.md)

The score uses metric time. The performance supplies the tempo map from metric positions to seconds for the voice, band and mix ([decision 0018](../../decisions/0018-metric-clock.md)). The resolved production timeline gives consumers a common origin, duration and named cues. A beat cue uses the tempo map. A cue for a particular occurrence of a word uses its performed onset or end. A cue specified in elapsed time keeps that time.

Danny Boy declares cues in [`cues.json`](../../../songs/danny-boy/cues.json). A `beat` cue pairs a zero-based line number or a named instrumental section with an offset in eighth notes. A `word` cue names the word, its one-based `occurrence` in the song and the `edge` (`onset` or `end`). An `elapsed` cue gives seconds from the production origin. The resolved file contains the origin, duration, named cue times and performed word spans in seconds. The film adapter uses the duration and word spans in its existing format. Its authored scene cuts remain elapsed-time positions.

```mermaid
flowchart LR
  song[song score] --> model[score model]
  arr[arrangement scores] --> model
  model --> check[score check]
  model --> perf[performance: rules, presets, overrides]
  pfile[performance file] --> perf
  perf --> tempo[tempo map]
  perf --> voice
  perf --> band[band: player model]
  tempo --> voice
  tempo --> band
  tempo --> mix
  tempo --> timeline[production timeline]
  perf -->|performed word times| timeline
  timeline --> film[film adapter]
```

Caption: one performance supplies the tempo map and word timing used to resolve the production timeline.

## Performance

A performance is rule weights, mood presets and explicit overrides ([decision 0019](../../decisions/0019-performance-rules.md)). The rules start from a subset of the KTH performance rules. An override is a performing-edition mark in the score where notation has one (tenuto, fermata, caesura, hairpin, *senza vibrato*), and an entry in the performance file otherwise. Each mood label is a preset of rule weights and voice colour. Instrumental parts are played by a player model per instrument family.

Danny Boy is migrated first with its current values as overrides. The reference for the timeline, production and arrangement increments is [`cd3ac1e15294266954640e3171ce698d545480a2`](https://github.com/angloc/concert/commit/cd3ac1e15294266954640e3171ce698d545480a2), packaged as `VERSION_TAG=v0.0.0` on Debian 13 x86-64 with glibc 2.41, CPython 3.13.5, uv 0.13.9 and the revision’s `uv.lock`. Compare timing and audio, including whole-artifact bytes where the representation is preserved. The intermediate chord list resolves its half-bar marks through the tempo map. Those timestamps differ from the reference list, which divided elapsed bar time in half. The arrangement and film do not consume the intermediate chord list.

| Reference output | SHA-256 |
| --- | --- |
| `build/timeline.json` | `eb8806b2746a1d835a9ae96a4b36dfeccafd4925da011403341df179a3070f36` |
| `build/mix.wav` | `e22d706b2cb2a66c861bce2ca353e79ab82e864a1045d8c4968654d51a48e375` |
| `build/song.flac` | `3111fbae39863ef073a3088a369a6d77550ebc5b139814c16586d9bd06c4fec1` |
| `dist/bide_0.0.0.html` | `5863751e2deb5adc4ef1f316574cc38ec7094b3781b2112567e93113dcc8588a` | Rules then replace overrides, one listening verdict at a time. The number of overrides left is the measure of how much hand-tuning the model still needs.

## Checks

`concert-score-check` reports bar-length and lyric errors and pitch departures from the key signature or chord line. It compares each part with the chord line, taking the first part with chords if there is no separate chord-only part. Findings identify the part, bar and beat in quarter notes, with beat 1 at the start of the bar. Strict mode fails on bar-length and lyric errors. Key and chord departures are advisories. The package build checks the Danny Boy ABC fixture before rendering. The range check against a singer or instrument is not yet built.

## Relation to current code

| Now | In the description model |
| --- | --- |
| `src/concert/performance/score.py`: tune, syllables, ARPAbet phones, `CH`, moods, `FEEL` | song score; phones from the lexicon; chord line in the score; moods and stretches in the performance |
| `src/concert/performance/perform.py`: `LATE`, `CUT`, `VIB`, `ARC`, `COL`, line-specific code | rules, presets and overrides in the performance |
| `src/concert/voice/persona.py` | personas as presets over the singer, spans in the performance |
| `src/concert/band/arrange.py` | arrangement scores, player model and player parameters |
| the tempo map in `build/score.json` and the cues in `build/production-timeline.json` | one performance clock and one resolved production timeline |
| `singers/<name>/profile.json` engine settings | measurable quantities; engine settings derived ([decision 0020](../../decisions/0020-measurable-singer-profiles.md)) |
