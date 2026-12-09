# Produce a song with Concert

Use a configured Concert checkout. The [developer setup](../../README.md#developing) installs the command and synthesiser dependencies. Once the environment is ready, run the commands from your song directory with the checkout's virtual environment on `PATH`.

## Author a song

1. Create a folder for the song outside the checkout. Write the melody and words in ABC, or export a MusicXML score. Name the vocal part `Voice` or use its actual written name in the cast.
2. Write a lexicon entry for each sung word. Choose a bundled accent and voice. Check that the lyric syllables and the stressed lexical sets agree.
3. Write the song descriptor, performance settings and cue sheet. Add one performance phrase at the first sung note. Add a phrase when the musical line or intention changes. Use the score's tempo and dynamics for the first take.
4. Write a production that points to the song descriptor and assigns the cast. Add an arrangement only if the song needs accompaniment or backing voices on a separate score.
5. Check the production. Fix errors in the cited file and field. Review advisories in their musical context before rendering.

The [format reference](formats-v1.md) gives the input fields. [Row Home](../../songs/row-home/song.json) shows a short written score, lexicon, performance and cues together. Its [production](../../songs/row-home/production.json) adds a harp.

## Check, render and listen

From the song folder, with `concert` on `PATH`:

```bash
concert check production.json
concert check production.json --json
concert render production.json --build take --fit
concert export --build take --out take.flac
```

The check prints resolved file paths and cast parts. Verify these paths if you supplied a resource with the same name as a bundled one. For a JSON report written to stdout, use `--json`. Check exits with status 1 on an error and 0 when the production has only advisories or no findings. See the [report fields](formats-v1.md#check-report).

A written score finding names a part and position. For example, `out-of-key` may mark an intentional accidental. Check whether `out-of-range` suits the cast voice or instrument before continuing. A file finding uses a JSON Pointer. For example, a cue at `/cues/entrance/word` needs a word that the lead sings at the requested occurrence. Re-run the check after changing the word or occurrence.

Listen to `take/mix.wav` and inspect `take/plan-check.json` for vocal timing or articulation advisories. These are separate from written-score findings. For a mix-only change such as a stage angle or room level, use `concert remix --build take`, then run `concert export` again. Re-render after changes to the score, cast resources, cues or performance. Omit `--fit` when the same voice already has fitted shapes in the take directory. Keep the build directory with its stems and manifest if you intend to remix it.

Pass `--resource-path PATH` to `check` or `render` to add a named resource root. Repeat the option for more roots. The command searches those roots in order, then `CONCERT_PATH`, then bundled resources. See [resource lookup](../knowledge/description/model.md#production-timeline) for root layouts.

## Plan and audition a line

Use a rehearsal build directory for plans and auditions. A full take can supply fitted shapes and accompaniment.

```bash
concert plan production.json --build rehearsal --from-render take
concert plan production.json --build rehearsal --from-render take --prosody edit.json
concert audition production.json --build rehearsal --from-render take --prosody edit.json --out line.wav
```

Open `rehearsal/prosody-score.json` in the offline editor if your production is absent from its score list. Select a line, change syllable timing or dynamics and download the edited document as `edit.json`. The current lead score must match the score in the export. The quarter-note positions use the performed tempo map, and the edit keeps the rest of the cast on its existing clock. A line edit supplies dynamics for the whole line.

Inspect `rehearsal/resolved-plan.json` for the resolved timeline, instrumental controls and each performer's report. Instrumental findings cover written parts and arrangements. Vocal reports also cover feasibility and any unresolved syllables. `--strict` makes unresolved vocal shortfalls fail planning before synthesis. Add `--resource-path PATH` when your production uses a custom resource root.

With one edited line, the audition selects it automatically. For another line or multiple edits, pass `--line N` using the one-based number shown in the editor. Without `--from-render`, auditions are dry vocal takes. Use `--performer ID` to hear another cast singer's line without a lead edit. With `--from-render`, the lead audition uses the matching take's unaffected backing and instrument stems, cut to the same time span with the room disabled. If the take's render inputs or stem files have changed, the audition fails so you can refresh the take or listen to the voice on its own.

The rehearsal outputs include `audition.json` with the excerpt bounds and reused stem hashes. `stage-timings.json` records planning, fitted-shape reuse and time to WAV. A full render records its synthesis and mix timings in the same filename.
