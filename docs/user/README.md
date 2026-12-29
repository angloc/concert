# Produce a song with Concert

Run `make native-cli` after [developer setup](../../README.md#developing). Put the checkout’s `build/editor-engine/release` directory on `PATH` to run `concert` from your song folder. The virtual environment’s `concert` command also launches this binary.

[Making your lyrics sing](making-lyrics-sing.md) is a short listening exercise for songwriters. It introduces stress, joined vowels and emphasis, using the pronunciation controls in the offline editor.

## Author a song

1. Create a folder for the song outside the checkout. Write the melody and words in ABC, or export a MusicXML score. Name the vocal part `Voice` or use its actual written name in the cast.
2. Write a lexicon entry for each sung word. Choose a bundled accent and voice. Check that the lyric syllables and the stressed lexical sets agree.
3. Write the song descriptor, performance settings and cue sheet. Add one performance phrase at the first sung note. Add a phrase when the musical line or intention changes. Use the score's tempo and dynamics for the first take.
4. Write a production that points to the song descriptor and assigns the cast. Add an arrangement only if the song needs accompaniment or backing voices on a separate score.
5. Check the production. Fix errors in the cited file and field. Review advisories in their musical context before rendering.

The [format reference](formats-v1.md) gives the input fields. [Row Home](../../songs/row-home/song.json) shows a short written score, lexicon, performance and cues together. Its [production](../../songs/row-home/production.json) adds a harp.

### Find the part names

From the checkout, run `make native-engine` once. You can then use the resulting program on its own.

```bash
build/editor-engine/release/concert-native catalogue songs/danny-boy/score.abc
```

Substitute your own [ABC, MusicXML or MXL file](formats-v1.md#native-score-input). The JSON result lists each part's ID, name, bar count and note count. Use the name for the cast. This checks the score structure. To check a production without Python, save the full path to the native program before changing directory.

```bash
checker="$PWD/build/editor-engine/release/concert"
cd /path/to/my-song
"$checker" check production.json
"$checker" check production.json --structure
"$checker" check production.json --resource-path /path/to/my-library --json
```

The native command accepts the [optional performance and pronunciation guide](formats-v1.md#native-production-input). It uses the same resource search order and report format as the Python command. When moving the executable, copy the actual `concert-native` binary and place the resource folders (`songs`, `singers`, `accents` and `instruments`) beside it or supply their parent with `--resource-path`.

### Audition a singer from a production

Run these commands from the checkout. The first lists each singer’s events, including the zero-based line numbers. The second renders the part named `lead` on line 2 (the third phrase) through the fitted tenor and saves the sound. Use a fresh output filename. The singer folder needs the matching `compiled.voice` beside the profile.

```bash
native=build/editor-engine/release/concert-native
song=songs/leaving-of-liverpool/production.json
"$native" plan --production "$song" > plan.json
"$native" audition "$song" lead 2 california.f32
ffplay -nodisp -autoexit -f f32le -ar 44100 -ac 1 california.f32
```

For the second Liverpool occurrence, use line 8 and another output filename. Compare “For I’m bound” with “I’m bound once more”. The [performance settings](formats-v1.md#sing-two-words-together-or-two-vowels-on-one-note) make room for a longer “bound” in the first line and two vowels on the final note of “California” in both.

The solo clip includes a lead-in for the breath and a short tail. To locate the line in the song, use the [performed clock](formats-v1.md#inspect-the-performed-clock). A singer assigned only to refrains keeps the original phrase numbers. Choose a line that appears in that singer’s events.

## Edit and play productions offline

Open `prosody-editor_<version>.html` in a browser. Choose a bundled score and singer, select a line and move a syllable or change its dynamics. **Preview singer line** auditions the selected phrase. For Row Home, select **Render full production mix**, then **Render production** to hear the full ten-second stereo mix, including the harp and room, with edits from both lines. Try the [split and restore exercise](making-lyrics-sing.md#try-a-split-without-rewriting-the-lyric) to compare two readings of one note. Save the edits as prosody JSON to reopen them later.

Select a sung syllable on the ruler. The dashed outline shows the written span. The filled lozenge shows how long the singer sounds. Drag the right edge left to leave a gap. Drag the middle to move the sound within the available space. The left edge can borrow time from the previous sound if its release follows this onset. Hold Shift to ignore beat and bar snapping. Use **+** to enlarge short syllables and **Fit** to see the whole line without scrolling.

Open **Timing and gain** for precise values. The start readout measures the vowel beat against its written start. The end readout includes closing consonants. Use the arrow keys for 10 ms steps or Shift with an arrow for 1 ms. The rod and **Gain** adjust the same level. A release must leave room for the final pitch, vowel and closing consonants. Drag the divider between split sounds to redistribute time. During reassignment the outer span and gain stay fixed. Open **Phrase timing and dynamics** to change tempo for the whole line. **Final stretch** scales only the last syllable after that tempo change. At 120%, a 500 ms ending gets 600 ms. **Phrase gain** adds the same adjustment to every syllable in this singer’s line. Try +3 dB for a lift or −3 dB for a quieter reading. Choose **Hear proposal** to compare before applying.

**Hear sound** plays the selected sung syllable at its score pitch. **Hear applied** plays the committed line. **Hear proposal** plays the current draft. Choose **Apply changes** before moving to a different word. Compare the results with **Undo** and **Redo**. Use **Vowel sounds and movement** to choose sounds and drag the transition band. Open **Join, split or move a boundary** to change assignments. See the [listening exercise](making-lyrics-sing.md) and [portable document format](formats-v1.md#offline-pronunciation-edits).

Click a syllable in the accented word. Bold shows the selection and underlining identifies your stress choices, even when they match the singer’s usual reading. **Syllable stress** changes the accent. **Expressive emphasis** applies to the word and **Syllable emphasis** takes priority for one syllable. Each field shows the effective choice and where it came from. **Inherited** follows the available defaults. A Reset prediction takes account of the other changes you have yet to apply. Use **Reset** below a field and apply the change to remove that override. **Reset timing** and **Reset loudness** act immediately on the selected ruler position. If a neighbour blocks the written start, move the neighbour first.

### Keep two interpretations

In *The Wild Rover (ensemble)*, enter a name such as **Quiet verse** and press Enter. Select a singer, change a syllable and choose **Apply changes**. Choose **Duplicate performance**, name the copy **Stronger chorus** and edit another singer. Switch between the two with **Performance**. Each remembers its last singer and each singer’s last line and syllable.

Undo and Redo follow the edits across the cast, returning to the affected singer. Use Ctrl+Z, Ctrl+Y or Ctrl+Shift+Z outside text fields. A duplicate starts with the committed music and an empty history. Apply a proposal before switching away or duplicating.

The preview follows the singer’s register and high-note vowel settings. It also applies the phrase’s persona. Try the last eight lines of Danny Boy to hear the ageing and ghost voices. A written pitch slide must fit the singer’s agility at the performed duration.

The bundled editor saves locally after changes. Reopen the same file in the same browser profile and choose **Resume saved work**. **Work without saving** preserves the previous save. If storage is blocked, full or incompatible, or another window changed the save, download the current performance before closing. Browser storage can disappear when you clear site data, move the file or replace the editor.

**Download JSON** and **Copy JSON** include every vocal part of one performance. Open the file or paste the JSON in another copy of the matching editor. It opens on the lead, without local history. Reopening an existing identity creates a separate copy. For the Python timing workflow, use **Download singer timing JSON** under **Audition the edited line**. This leaves out articulation and other singers.

### Build the offline editor

From a configured checkout, `make prosody` builds the unified page at `build/production-prosody.html`. For the native reference workflow, `make production-editor` builds an internal parity fixture at `build/row-home-editor.html` and a prepared production packet at `build/production-editor/production.bin`. The same packet can be rendered to a stereo WAV by the native binary from the build. You can copy the binary and packet to a machine without Python.

```bash
build/i31-production/release/concert-production --wav \
  build/production-editor/production.bin build/row-home.wav
```

## Check, render and listen

For a [native recording](formats-v1.md#native-recording) of up to four minutes, run these commands from the checkout. Choose a fresh directory for each take.

```bash
make native-engine
build/editor-engine/release/concert-native render songs/row-home/production.json --build take
```

Listen to `take/mix.wav` or open the dry tracks separately. To compare steel and nylon strings, save two copies of the production beside the original. Replace `lever-harp` with `acoustic-guitar` in one and `nylon-guitar` in the other. Keep the written part name so [individual note overrides](formats-v1.md#plucked-strings) still apply. Use a fresh directory for each native render. Compare the two `stem_guitar.wav` files at the same playback gain. To hear them together, use the [ensemble example](formats-v1.md#plucked-ensemble). The [build manifest](formats-v1.md#native-build-manifest) lists each performer’s dry track, stage settings and file checksum.

To move the lead to the left, set `"stage_degrees": -30` on the lead cast member in the production file. Save it and reuse the recorded tracks with [native remix](formats-v1.md#native-remix).

```bash
build/editor-engine/release/concert-native remix --build take
```

Listen to `take/mix.wav` again. To hear the singers more clearly, try setting `"band_db": -3` inside `mix` and repeat the command. For less reverberation, try `"wet_db": -6` with the room enabled. Restore the original settings and remix again to recover the first master.

To try a [cue-driven room change and fade](formats-v1.md#native-recording) in Row Home, use the example in the format guide and remix the take. Listen for the lead doubling just before the second “Row” and silence from the interlude onwards.

To save the latest mix as [lossless FLAC](formats-v1.md#native-export), run

```bash
build/editor-engine/release/concert-native export --build take --out exports/take.flac
```

Repeat the command after a remix to replace the previous export.

To add [backing singers](formats-v1.md#backing-singers), give each a cast name, a voice and a part. Two singers or instrumentalists can read the same part and still have separate tracks. To bring in a singer or player for the chorus alone, [select the chorus](formats-v1.md#selecting-sections) on that cast member. Adjust [timing and loudness](formats-v1.md#timing-and-loudness) on the individual cast entry. For a natural double, give the two performers different [variation seeds](formats-v1.md#seeded-variation) and small pitch and timing spreads. Listen to the master to hear their stage positions.

To add [footfalls](formats-v1.md#footfalls), put the steps in the shared performance file. You can vary their timing and weight without adding a player to the cast.

For a sustained [reed-pipe drone](formats-v1.md#reed-pipes), tie the chord across the bar line. Shape the swell and release with a single pressure curve on the first attack.

To hear the [low whistle](formats-v1.md#low-whistle), give it a single melody line. Compare two separately tongued notes with the same pair under a slur, then try a slide into the first note.

To add a [bodhrán](formats-v1.md#frame-drum), write a percussion voice in the arrangement. Compare an accented stroke with a hand-damped stroke on the dry track.

Check and record from the song folder. Choose a new take directory each time.

```bash
concert check production.json
concert check production.json --json
concert render production.json --build take
concert export --build take --out take.flac
```

The native `--structure` option also shows the [interpretation of each phrase](formats-v1.md#inspect-the-interpretation), including inherited settings.

The check prints resolved file paths and cast parts. Verify these paths if you supplied a resource with the same name as a bundled one. For a JSON report written to stdout, use `--json`. Check exits with status 1 on an error and 0 when the production has only advisories or no findings. See the [report fields](formats-v1.md#check-report).

A written score finding names a part and position. For example, `out-of-key` may mark an intentional accidental. Check whether `out-of-range` suits the cast voice or instrument before continuing. A file finding uses a JSON Pointer. For example, a cue at `/cues/entrance/word` needs a word that the lead sings at the requested occurrence. Re-run the check after changing the word or occurrence.

Listen to `take/mix.wav` and keep the stems and `manifest.json` together. For a mix-only change such as a stage angle or room level, use `concert remix --build take`, then export again. Record a fresh take after changes to the score, cast resources, cues or performance.

Pass `--resource-path PATH` to `check` or `render` to add a named resource root. Repeat the option for more roots. The command searches those roots in order, then `CONCERT_PATH`, then bundled resources. See [resource lookup](../knowledge/description/model.md#production-timeline) for root layouts.

## Plan and audition a line

Run `concert plan --production production.json` for the performed clock and each singer’s written catalogue. For a dry preview use `concert audition production.json lead 0 line.pcm` with the cast ID and a zero-based line number. Output is 44.1 kHz mono little-endian float32.

For saved edits, fitting or accompanied auditions use the Python reference commands from the checkout’s virtual environment. Prepare a separate reference take with `concert-reference render production.json --fit --build reference`. Native takes and reference builds have different manifests.

```bash
concert-reference plan production.json --build rehearsal --from-render reference
concert-reference plan production.json --build rehearsal --from-render reference --prosody edit.json
concert-reference audition production.json --build rehearsal --from-render reference --prosody edit.json --out line.wav
```

Open `rehearsal/prosody-score.json` in the offline editor if your production is absent from its score list. Select a line, change syllable timing or dynamics and download the edited document as `edit.json`. The current lead score must match the score in the export. The quarter-note positions use the performed tempo map, and the edit keeps the rest of the cast on its existing clock. A line edit supplies dynamics for the whole line.

Inspect `rehearsal/resolved-plan.json` for the resolved timeline, instrumental controls and each performer's report. Instrumental findings cover written parts and arrangements. Vocal reports also cover feasibility and any unresolved syllables. `--strict` makes unresolved vocal shortfalls fail planning before synthesis. Add `--resource-path PATH` when your production uses a custom resource root.

With one edited line, the audition selects it automatically. For another line or multiple edits, pass `--line N` using the one-based number shown in the editor. Without `--from-render`, auditions are dry vocal takes. Use `--performer ID` to hear another cast singer's line without a lead edit. With `--from-render`, the lead audition uses the matching take's unaffected backing and instrument stems, cut to the same time span with the room disabled. If the take's render inputs or stem files have changed, the audition fails so you can refresh the take or listen to the voice on its own.

For repeated dry auditions of a single edited line, save an unedited plan once and write the audition to a separate directory.

```bash
concert-reference plan production.json --build rehearsal
concert-reference audition production.json --from-plan rehearsal --build preview --prosody edit.json --out line.wav
```

`--from-plan` reuses the fitted voice and previous phrase plans. The planner searches again for the edited phrase and any phrase whose feasibility search used pitch samples changed by the edit. The audition report lists those lead phrases in `replanned_lines`. Refresh the unedited plan after changing the production inputs or compromise rules. Keep the saved plan directory separate from the audition output.

The rehearsal outputs include `audition.json` with the excerpt bounds and reused stem hashes. `stage-timings.json` records planning, fitted-shape reuse and time to WAV. A full render records its synthesis and mix timings in the same filename.

## Author and audition a bowed-string instrument

Create `instruments/<name>/model.json` under a resource root. Assign the name to an instrumental cast member's `instrument` field. Start with the [fiddle](../../instruments/fiddle/model.json), [viola](../../instruments/viola/model.json), [cello](../../instruments/cello/model.json) or versioned [double bass](../../instruments/double-bass/model.json) profile.

For a native recording, follow the [bowing, plucking and section examples](formats-v1.md#bowed-strings). The longer range auditions below use the Python player.

New bowed-string profiles declare `"format_version": 1` and `"family": "bowed"`. Concert checks versioned profiles when checking or rendering the instrument. Existing unversioned profiles still load.

| Setting | Units and effect |
| --- | --- |
| `body` | Required. `cello` selects the lower body preset. `viola` and `violin` share an upper-register design with distinct native resonance tables. |
| `pitch_range_midi` | Required. Inclusive low and high sounding MIDI note numbers, in ascending order from 0 to 127. Write the supplied double bass scores at sounding pitch. |
| `body_scale` | Frequency multiplier from 0.5 to 1.5, default 1. Scales the preset's resonances and output filter frequencies without transposing the notes. |
| `tuning_cents` | Pitch offset in cents, default 0. |
| `bow.friction_noise` | Non-negative, dimensionless modulation of the bow friction, default 0.03 for a solo or 0.052 for a group. |
| `bow.player.finger_transition` | Positive seconds for a pitch change under a slur, default 0.035. A longer explicit portamento takes precedence. |
| `bow.player.force_scale` | Positive multiplier on bow force, default 1. |
| `bow.filter.brightness` | Positive multiplier on the bow filter's cutoff frequency, default 1. |
| `bow.filter.hiss` | Non-negative gain for sustained bow noise, default 0.15. |
| `bow.register_voicing` | Optional gradual change keyed to sounding pitch. `start_hz` and `width_hz` are positive frequencies in Hz. At the end of the band the bridge distance is multiplied by one minus `distance_reduction` (from 0 up to 1, exclusive), and the filter cutoff by one plus `brightness_boost` (non-negative), subject to the filter's cutoff cap. |

From the checkout, render the shared written passage and each instrument's range and articulation probe:

```bash
for instrument in fiddle viola cello double-bass; do
  for probe in common range; do
    uv run python -m concert.band.audition \
      "songs/bowed-string-audition/$instrument-$probe.json" \
      --out "build/bowed-auditions/$instrument/$probe"
  done
done
```

Play each dry `stem_strings.wav` at the same volume. The common passage uses the same sounding notes and dynamics for all four instruments. Listen to the held note, slur, alternating strokes, staccato and pizzicato-to-arco change there. The range probes start with the open strings and continue into the stopped register. For a new profile, copy the common production and point it to the profile. Copy a range production and write a score for the new instrument. Keep the common score, seat and gain fixed, and resolve any score findings before comparing. Use `!open!` on open strings to suppress vibrato.

The double bass renders the open E1 at about 41 Hz. In the supplied range probe, its steady RMS level is about 5 dB below the following open A1, measured from 0.35 to 0.95 seconds after each written onset. The profile lowers the body resonances. The chosen upper-register take moves the bow towards the bridge and opens the bow filter above 110 Hz. The range audition reaches sounding G4. The four open-string notes match the original audition sample for sample. The shared engine uses one bowed-string model and the same pizzicato exciter. Independent body modes and per-string tension, damping and bow behaviour would require engine changes.
