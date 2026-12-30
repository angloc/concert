# Short production comparisons

The reference application was angloc/concert at `186b4066e1634b003b164eb6c24c8af95781ec8f`, with the locked Python 3.13 environment, default seeds and default diction settings. Capture used the Row Home production and the thirteen-line vocal edit fixture. Both plans used the same fitted singer. These files are test inputs. Normal verification only reads them.

| File | Evidence |
| --- | --- |
| check.json | Text and JSON output on both streams for valid and invalid productions. Only the checkout and case directory names become `$ROOT` and `$CASE`. |
| diction.json | First phrases of Row Home and Danny Boy, including resolved phonemes, durations and the tenor persona comparison for 29:5/2. |
| audio.tar.xz | Production packet, harp WAV digest, room settings and input lengths, vocal controls, editor packets, edits and their independently planned targets. |
| dsp.tar.xz | Five dry voice requests, the ordinary and expressive Python waveforms, the complete vocal stem, sample clocks, room manifest and checksums. |
| *.f64le.xz | Two early reflection outputs and one late tail, each in planar stereo at binary64 precision. |
| mix.flac | Lossless 44.1 kHz stereo master from the Python render. |

The [runner](../../../benchmarks/rust_verify.py) compares every edited sample and the original stereo mix. The stem checks reuse the voice and harp packets and harp gain from the same production. The four original dry packet formats share one waveform. The breath and modulation case has its own waveform. The room check regenerates seeded broadband inputs followed by silence and verifies their hashes before comparing the outputs. These checks retain the original clocks, peak limits and 100 ms RMS windows. The complete mix covers the original musical inputs. The same [editor builder](../../../benchmarks/parity.py) serves Rust and JavaScript checks.

## Reproduce the evidence

The historical commands below require the [last checkout with the Python application](https://github.com/angloc/concert/tree/a0a7c72dcdaa319f21e4c60430808b305547c2a3).

The DSP references came from the Python application at `d038c4c38d2568b08331fb72fd25c67f963f2a4d` using the locked environment and the existing `audio.tar.xz`. To recapture just these outputs with the I32f.9 scripts, leave `BIDE_LEGATO` unset and run the following from the repository root in a disposable checkout.

```sh
PYTHONPATH=benchmarks uv run --locked python -c 'from capture_parity import capture_dsp; capture_dsp()'
```

The [historical benchmarks](https://github.com/angloc/concert/blob/a0a7c72dcdaa319f21e4c60430808b305547c2a3/benchmarks/reference.mk) accepted local plans and recordings. Neither these experiments nor fixture capture runs during Rust verification.

For a complete recapture, use a clean checkout with the reference implementation and [capture script](https://github.com/angloc/concert/blob/a0a7c72dcdaa319f21e4c60430808b305547c2a3/benchmarks/capture_parity.py) from this increment. Leave `BIDE_LEGATO` unset. Generate in a disposable checkout and review any differences before replacing fixtures.

```sh
make reference-audio PRODUCTION=songs/row-home/production.json
uv run --locked concert-reference plan songs/row-home/production.json --from-render build --build build/rust-reference-plan
uv run --locked concert-reference plan benchmarks/fixtures/vocal-edits/production.json --from-render build --build build/vocal-edits-plan
uv run --locked python benchmarks/capture_parity.py
```
