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
