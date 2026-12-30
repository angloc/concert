# Short production comparisons

The reference application was angloc/concert at `186b4066e1634b003b164eb6c24c8af95781ec8f`, with the locked Python 3.13 environment, default seeds and default diction settings. Capture used the Row Home production and the thirteen-line vocal edit fixture. Both plans used the same fitted singer. These files are test inputs. Normal verification only reads them.

| File | Evidence |
| --- | --- |
| check.json | Text and JSON output on both streams for valid and invalid productions. Only the checkout and case directory names become `$ROOT` and `$CASE`. |
| diction.json | First phrases of Row Home and Danny Boy, including resolved phonemes, durations and the tenor persona comparison for 29:5/2. |
| audio.tar.xz | Production packet, harp WAV digest, room settings and input lengths, vocal controls, editor packets, edits and their independently planned targets. |
| mix.flac | Lossless 44.1 kHz stereo master from the Python render. |

The [runner](../../../benchmarks/rust_verify.py) compares every edited sample and the original stereo mix. It reuses the plucks in the production packet for the separate harp check. The dry voice and complete vocal stem retain their independent Python DSP comparisons. The room test uses seeded broadband input followed by silence for each captured send. The complete mix covers the original musical inputs. The same [editor builder](../../../benchmarks/parity.py) serves Rust and JavaScript checks.

## Reproduce the evidence

Use a clean checkout with the reference implementation and [capture script](../../../benchmarks/capture_parity.py) from this increment. Leave `BIDE_LEGATO` unset. Generate in a disposable checkout and review any differences before replacing fixtures.

```sh
make reference-audio PRODUCTION=songs/row-home/production.json
uv run --locked concert-reference plan songs/row-home/production.json --from-render build --build build/rust-reference-plan
uv run --locked concert-reference plan benchmarks/fixtures/vocal-edits/production.json --from-render build --build build/vocal-edits-plan
uv run --locked python benchmarks/capture_parity.py
```
