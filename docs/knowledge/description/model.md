---
type: architecture
title: Description model
description: The approved design for describing productions, songs, arrangements, performances, singers and instruments as data with minimal redundancy, and how the description reaches the engine.
---

# Description model

Score interchange and the audio production path are implemented. The [project plan](../../../PROJECT_PLAN.md) tracks the remaining audio and video work.

## Shared written score

The [Rust score module](../../../crates/engine/src/score/) represents parts in document order. Each part owns a [clock](coordinates.md), notes, marks and chords. Pitched notes keep spelling and exact MIDI value. Rests, hidden notes and unpitched events remain distinguishable. Marks can carry an end position, staff, voice and pitch. Harmony keeps the symbol alongside root, bass and pitch classes.

Callers retain the original document. Readers attach half-open byte ranges to events and lyrics. Ranges refer to the unpacked member for an archive. Source locations do not affect equality. The [sung words](../performance/sung-words.md) derive from written lyrics without changing the notation needed for export.

The [native command and Wasm catalogue](../production-parity.md#authored-requests) use the same reader for [ABC](score-format.md#direct-abc-input), [MusicXML and MXL](score-format.md#direct-musicxml-input). The [reference models](../../../benchmarks/score-readers/README.md#shared-score-model) come from the Python production and export path. The [native checker](../../../crates/cli/src/check/) resolves each reference where written, merges arrangement defaults by performer and checks the cast against those parts. The [input contract](../../user/formats-v1.md#native-production-input) distinguishes automatic interpretation from a complete explicit performance. A bundled voice carries its resolved pronunciation guide into preview. A portable edit stores the score and the local choices. Missing beats follow the written starts. Missing dynamics, pronunciation and timing adjustments follow the selected performance.

## Aim

Each thing that varies between renders is described once, as data, at the weight of ordinary musical notation. A song is marked-up words and a tune, plus zero or more instrumental scores. Nothing in a song file is there only because the engine needs it. The engine, voice, band and mix stay song-neutral ([decision 0007](../../decisions/0007-songs-and-singers-in-folders.md)).

Danny Boy uses its [production definition](../../../songs/danny-boy/production.json), [ABC score](../../../songs/danny-boy/score.abc) and [performance settings](../../../songs/danny-boy/performance.json). The band plays the [instrumental score](../../../songs/danny-boy/arrangement.abc) with the players and overrides in the performance settings. [Row Home](../../../songs/row-home/production.json) uses the same path to play a different score with a baritone and harp in 3/4.

## Entities

| Entity | Holds | Form |
| --- | --- | --- |
| Production | shared timeline and one or both of an audio script and a video script | a top-level definition, initially in the song folder |
| Audio script | references to the score, arrangement, performance, singer profiles and mix settings | inputs selected by the production |
| Song | tune, words set under the notes, chord line; lexicon entries for words the shared lexicon lacks | a score in ABC or MusicXML, in `songs/<name>/` |
| Arrangement | the instrumental parts | scores in the same formats, in `songs/<name>/` |
| Performance | casting (singer, accent, instruments), key, personas over spans, tempo map, rule weights, mood presets, overrides, player parameters, mix | a data file in `songs/<name>/`, anchored to score positions |
| Singer | measurable quantities of a voice; personas as presets over it | `singers/<name>/` ([singer profile](../singer-profile.md)) |
| Accent | lexical sets to phones, consonant rewrites, permissions | `accents/<name>.json` (built) |
| Instrument | one instance of an instrument family: strings, body, tuning | data in `instruments/<name>/`; each family stays code |

A word's phones come only from the lexicon through the accent. The score holds no phones.

## Score

Scores are written in ABC 2.1 by an AI, or arrive as MusicXML from a notation program. ABC is read through abc2xml into MusicXML, and MusicXML is read with music21, into one score model in metric time ([decision 0016](../../decisions/0016-score-format.md)). Chord symbols are kept as written and parsed by the project ([decision 0017](../../decisions/0017-chord-symbols.md)). The evidence is in [score format evidence](score-format.md).

The [coordinate reference](coordinates.md) defines the position syntax used by checks, performance edits and score cues.

## Production timeline

A production names a song and optionally an arrangement. The song descriptor owns the melody score, pronunciation lexicon, performance interpretation and cues. Arrangement descriptors add written vocal or instrumental parts and cast defaults. A production assigns a voice and accent or an instrument to each performer. Each performer can specify a stage angle and the sections in which they appear. Voice performers can also set a timing offset and seeded variation. The loader also accepts definitions with the original `audio` object.

Named resources are looked up in the order of repeatable `--resource-path` options, then the roots in `CONCERT_PATH` (using the system path separator), then the bundled resources. A root can contain `songs/<name>/song.json`, `accents/<name>.json`, `singers/<name>/profile.json` and `instruments/<name>/model.json`. A named arrangement is a JSON file in the selected song's `arrangements/` directory. An explicit file path is relative to the descriptor that declares it.

Section names belong to the song. For example, `refrain` can select every contiguous group of phrases labelled `{"mood": "chorus"}`, while `refrain-2` can additionally filter on `verse`. A span can also name a pair of phrase anchors in bar-and-beat notation, with `@end` selecting the end of a phrase. A performer without `sections` follows their whole written part. See the [Wild Rover ensemble](../../../songs/wild-rover/ensemble.json). `make audio` uses it to write a mix and a resolved timeline. The Danny Boy package uses these files and the performance controls through its film adapter. A future video script can describe shots, cast, action and transitions. A video-only production can use elapsed time. [Decision 0024](../../decisions/0024-production-timeline.md)

The [written clock](../../user/formats-v1.md#inspect-the-written-clock) includes silent bars and precedes expressive timing. The performance supplies the tempo map from metric positions to seconds for the voice, band and mix ([decision 0018](../../decisions/0018-metric-clock.md)). The resolved production timeline gives consumers a common origin, duration and named cues. A musical cue uses the tempo map. A cue for a particular occurrence of a word uses its performed onset or end. A cue specified in elapsed time keeps that time.

The [coordinate reference](coordinates.md#cues) gives the cue selectors and version rules. An arrangement can select its own cue sheet when it supplies a different lead score.

The resolved timeline contains the origin, duration, named cue times and performed word spans in seconds. The film adapter uses the duration and word spans in its existing format. Its authored scene cuts remain elapsed-time positions.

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

### The production build

`concert check` validates authored JSON, resolves resources, checks each written part and prepares the shared musical clock without fitting voices or writing audio. The [check report](../../user/formats-v1.md#check-report) identifies input locations and lists resolved resources and cast. `concert render` stores the master, timeline, dry tracks and a `production-build.json` manifest in the chosen build directory. The manifest records the resolved production roots, stem paths and render inputs. `concert remix` checks the current production and stem contents against the manifest, and reapplies the mix without synthesis. `concert export` encodes the build's current master as lossless FLAC.

### New song and accent

A local resource root can supply `accents/scouse.json` and `songs/leaving-of-liverpool/song.json`. Give the song a written vocal score, a lexical-set lexicon for its lyrics, phrase interpretation, and a cue file that can start empty. The production casts a voice, names the accent and assigns the melody. Add instrumental and harmony parts and section names when the arrangement needs them. A synthesiser or score author can produce those files independently of Concert. A custom instrument model goes in `instruments/<name>/model.json` and can use an existing rendering family. A family with different synthesis behaviour also needs a renderer.

The bundled [Leaving of Liverpool production](../../../songs/leaving-of-liverpool/production.json) uses a four-verse adaptation of the Maitland-derived folk-revival tune at 104 bpm, with acoustic guitar and a tenor singing in the Scouse accent. The Library of Congress traces the folk-revival versions to Richard Maitland's version. [Library of Congress](https://blogs.loc.gov/folklife/2024/11/sung-by-women-too-patrick-tayluer-and-the-leaving-of-liverpool-part-2/)

`accents/scouse.json` and `accents/irish.json` provide reusable Liverpool and supraregional southern Irish English pronunciations. They cover 24 stressed lexical sets, four weak sets and the 24 core English consonants. An accent can merge categories, and the score still determines the length of each sung note. Liverpool examples include FOOT–STRUT and NURSE–SQUARE mergers, the regional BOOK group, lexical linking R and a word-final postvocalic dorsal fricative. Both profiles also accept the optional BOOK, PRIDE and SOFT categories in the same lexicon. The Irish profile is rhotic and uses dental stops for the TH and DH inputs. These are synthesis baselines for named varieties. Some contextual variants and the quality of sustained vowels need listening calibration. Existing productions point to `irish-performance.json` to keep their previously tuned interpretation. [Liverpool English](https://eprints.lancs.ac.uk/id/eprint/4011/) · [Irish English phonology](https://api.pageplace.de/preview/DT0400.9783110197181_A19971649/preview-9783110197181_A19971649.pdf#page=108)

The external-production test exercises an independently supplied harp model and a FOOT–STRUT vowel choice. The phoneme tests exercise all vowel and consonant categories separately from any song.

## Performance

A performance can set `glide_advance_ms` by realised diphthong phone. Liverpool uses `{"AY": 50}`. The glide starts at its usual time and finishes up to 50 ms earlier, limited to a quarter of the vowel's duration. The same gesture is used for preflight and synthesis. The performance also uses two syllable `late_seconds` offsets to give the ends of “landing” and “Frederick” more time within their phrases.

A performance is rule weights, mood presets and explicit overrides ([decision 0019](../../decisions/0019-performance-rules.md)). The rules start from a subset of the KTH performance rules. An override is a performing-edition mark in the score where notation has one (tenuto, fermata, caesura, hairpin, *senza vibrato*), and an entry in the performance file otherwise. Each mood label is a preset of rule weights and voice colour. Instrumental parts are played by a player model per instrument family.

Danny Boy is migrated first with its current values as overrides. The reference for the timeline, production and arrangement increments is [`cd3ac1e15294266954640e3171ce698d545480a2`](https://github.com/angloc/concert/commit/cd3ac1e15294266954640e3171ce698d545480a2), packaged as `VERSION_TAG=v0.0.0` on Debian 13 x86-64 with glibc 2.41, CPython 3.13.5, uv 0.13.9 and the revision’s `uv.lock`. Compare timing and audio, including whole-artifact bytes where the representation is preserved. The ABC chord line describes the existing accompaniment in each verse. The arrangement score records the actual pitches and voicings, as specified in [decision 0028](../../decisions/0028-danny-boy-performing-edition.md).

| Reference output | SHA-256 |
| --- | --- |
| `build/timeline.json` | `eb8806b2746a1d835a9ae96a4b36dfeccafd4925da011403341df179a3070f36` |
| `build/mix.wav` | `e22d706b2cb2a66c861bce2ca353e79ab82e864a1045d8c4968654d51a48e375` |
| `build/song.flac` | `3111fbae39863ef073a3088a369a6d77550ebc5b139814c16586d9bd06c4fec1` |
| `dist/bide_0.0.0.html` | `5863751e2deb5adc4ef1f316574cc38ec7094b3781b2112567e93113dcc8588a` |

## Checks

`concert-score-check` reports bar-length and lyric errors and pitch departures from the key signature or chord line. It compares each part with the chord line, taking the first part with chords if there is no separate chord-only part. Findings identify the part and the written `bar:offset` coordinate. Strict mode fails on bar-length and lyric errors. Key and chord departures are advisories. The audio build checks the production score before rendering and stops on score errors. A production check also reports notes outside the cast singer’s or instrument model’s declared range in sounding MIDI pitch. Range findings are advisories.

## Performance inputs

[Offline pronunciation edits](../../user/formats-v1.md#offline-pronunciation-edits) apply to one occurrence. The [phrase planner](../performance/sung-words.md) preserves lyrics and assignments. Reset word restores the production’s stress, emphasis, onset shift, gain, joins and vowel choices. Separate ruler edits survive.

`performance.json` declares vocal phrase starts as a written bar and zero-based quarter-note offset, for example `3:5/2`. Syllable overrides use the same position syntax. Each phrase selects a mood and can set explicit tempo stretches, colour and interpretation. Named instrumental sections supply the introductory, interlude and ending timing. Persona overlays are keyed by phrase start. See [authored units](coordinates.md#performance-and-instrumental-units) for timing and pitch fields.

### Performance rules

The production's `rules.weights` adjust six expressive rules. The planner takes dynamics and hairpin direction from the vocal score for the phrase arch. Final ritard lengthens a phrase's last syllable. Punctuation and breath marks lengthen their syllable, and duration contrast lengthens longer notes and shortens shorter ones relative to the phrase median. High-loud varies level with pitch. Melodic charge adds level according to the note's circle-of-fifths distance from the written chord root, or the tonic when no chord has appeared.

A `mood_presets` entry selects a voice `colour` and can supply its own `weights` over the production weights. A phrase selects the preset by its `mood` or explicit `preset` name. It can set its own `colour` and override individual `arc` values with `start`, `peak`, `end`, `peak_at`, `scoop` and `fall`. Phrase tempo overrides set the base stretch for the pickup, body, final syllable or rest. Punctuation and duration contrast still act locally on syllables. Performance files without `rules` use their explicit phrase settings.

`build/score.json` records the number of remaining comparable overrides under `rule_report`. A pinned baseline lets the build also report how many fields were replaced. The count covers six vocal arc components and four phrase tempo stretch fields. Syllable, diction, persona, colour, instrumental and structural settings fall outside that comparison.

The Danny Boy calibration uses the handwritten settings at [2741754](https://github.com/angloc/concert/commit/274175431a8c7eb09c257ce1869e824926667ee2). Bounded least squares fits the phrase arch against the three envelope levels, and fits the three timing weights against the performed syllable lengths before the closing phrase. The high-loud coefficient carries over at 0.18 dB per semitone. Chord tension adds up to 0.36 dB, with half that emphasis in hushed, worn and rest moods. The performance file keeps arc and tempo values that fall outside the comparison tolerances or control the closing cadence.

### Instrumental performance

The bowed-string player uses slurs to group notes under one stroke, up- and down-bow marks to set direction, and staccato to shorten notes. The score's `pizz.` and `arco` directions change the technique of the following notes. Bowing and plucking excite the same body model. The player holds open-string pitches steady. Instrument profiles can set bow pressure, noise, filter brightness and the default finger transition under a slur. The double bass uses the cello-shaped body response scaled to lower frequencies. The scale changes radiation for both arco and pizzicato while the written pitches continue to drive the string. See the [bowed-string profile fields](../../user/README.md#author-and-audition-a-bowed-string-instrument).

For ordinary bowing, the model places the bow about a tenth of the vibrating length from the bridge, with small adjustments for dynamics and bow motion. On an upward shift along one string, that fraction gives a smaller physical distance as the vibrating length shortens. The double bass profile adds register voicing above 110 Hz, moving the bow nearer the bridge and raising the bow filter cutoff. Choosing a contact point, speed and force for a particular string and stopping position would require modelling which string the player uses.

The arrangement names its instrumental score. The production cast assigns reusable instrument models to the written parts. The arrangement starts at the production origin. Its metric positions include the intro, any interludes and the outro. A vocal score can omit written instrumental music while still supplying those spans to the shared clock.

Guitar arpeggios are strums. Upstroke marks reverse string order and staccato damps a chord. The bodhrán reads unpitched events from an ABC percussion voice. An accent strengthens the strike and staccato damps the drumhead.

The `players` object in the performance file is keyed by written part name. Write pitches, chords, note values, dynamics, ties, rolls and harp harmonics in the score. Player settings specify features such as a harp's lay-back and the spread of arpeggios. Sustained parts can declare phrase starts, player counts and gain. A note override's `start` or `end` can specify `offset_quarters` on the metric clock and a fine `offset_seconds` correction. Each note with overrides counts once in the band report. Pipe envelope points in `shape_quarters` use quarter-note offsets from the note's written start. A footfall specifies `at_quarters` from the production clock origin, `offset_seconds` and `weight`. Player lay-back, timing spread, roll spread, strum spread and note ring lengths use the `_seconds` suffix.

## Mix settings

Use `stage_degrees` on an individual performer. The original grouped mixes use `mix.stage_degrees` to map rendered stems to angles as heard by the listener. Use `voice`, `harp`, `strings`, `whistle`, `other`, `guitar` or `bodhran`. Angles run from −90° on the left to 90° on the right, with 0° straight ahead. The `strings` stem seats the whole section, including the fiddle in Wild Rover.

The mixer uses equal-power panning for the centre component of each configured stem and narrows the stereo spread towards the edges. Omitted stems use their existing placement. Stage angles affect direct sound. The chapel reflections use the room's own source positions.

`mix.band_db` sets the band gain before vocal ducking and final loudness mastering. The default is 0 dB. The mixer's `--band` option overrides the production setting. `mix.room` defaults to `true`. Set it to `false` for dry playback, including at cues that would change the room. With the room enabled, `mix.wet_db` trims the room sends and `--wet` overrides that trim.
