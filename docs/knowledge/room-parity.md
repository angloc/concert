---
type: evidence
title: Room processor parity
description: The room fixtures, numerical acceptance limits and native and browser benchmark results.
---

# Room processor parity

The historical commands below require the [last checkout with the Python application](https://github.com/angloc/concert/tree/a0a7c72dcdaa319f21e4c60430808b305547c2a3).

The reference boundary is the floating-point stereo output of each call to `early` (image-source reflections) or `fdn` (the late tail). The Python mixer supplies its actual preprocessed stem signals and resolved call settings. Compare each room result before the sends are summed into the mix and before mastering or PCM quantisation. This covers the samples that will later be returned to the mixer and keeps a quiet reflection or tail visible in the comparison.

## Acceptance

Both the native build and the browser worker must pass against the Python reference on every call in both fixtures.

- Produce finite left and right samples at 44,100 Hz, with the exact frame count, channel order and sample alignment of the reference. Use the samples as returned, with no gain adjustment, offset search, resampling or trimming.
- The maximum absolute sample difference in each channel must be at most `1e-6` on the normalised full-scale amplitude scale (−120 dBFS).
- In each channel and each consecutive 100 ms window (4,410 frames, including a shorter final window), the RMS difference must be at most the larger of `1e-8` full scale and `1e-4` times the reference RMS in that window. This is an 80 dB residual margin in active windows and an absolute floor for near-silence.

These are numerical tolerances for a port of the same DSP. The absolute peak check catches isolated errors and the local RMS check catches sustained changes even in quiet tails. Keep the Python processor's delay rounding, coefficient precision and operation order when implementing the port. A discrepancy outside the limits needs an explanation before any threshold changes.

CI uses the same numerical checks on [preserved Python responses](../../tests/fixtures/parity/README.md) to seeded broadband inputs followed by silence. The live timing experiment below uses the original musical sends.

## Reference procedure

Run from the repository root with the locked Python environment. Row Home is the complete ten-second production with voice and harp. The Danny Boy fixture is a dry lead-vocal audition passed through the chapel mixer on its own. Its fixture also exercises the longer room-change FDN with an onset explicitly set on the excerpt clock.

```sh
uv run --locked concert-reference render songs/row-home/production.json --fit --build build/i30-row-home
uv run --locked concert-reference audition songs/danny-boy/production.json --fit --line 12 \
  --build build/i30-danny-boy --out build/i30-danny-boy/voice.wav
uv run --locked python benchmarks/i30_room.py capture \
  build/i30-row-home build/i30-fixtures/row-home
uv run --locked python benchmarks/i30_room.py capture \
  build/i30-danny-boy build/i30-fixtures/danny-boy --ghost-on 0
```

The fixture's `room.json` records the sample rate, original stem checksums, individual input checksums, resolved parameters, output frame counts and reference checksums. Inputs are single-channel little-endian binary64 samples. Outputs use the same representation with all left samples first, then all right samples. Pass a new directory to `capture` or `replay` to preserve existing evidence.

```sh
uv run --locked python benchmarks/i30_room.py replay \
  build/i30-fixtures/row-home build/i30-replay/row-home
uv run --locked python benchmarks/i30_room.py check \
  build/i30-fixtures/row-home build/i30-replay/row-home
```

Repeat for `danny-boy`. To check another implementation, pass its output directory to `check` with the same output filenames and sample layout.

## Native and browser verification

After capturing both fixtures, install Rustup and set up the locked Python environment with Chromium. The benchmark runs on Linux. The [root toolchain file](../../rust-toolchain.toml) selects the native tools and WebAssembly target for the [room crate](../../crates/room/).

```sh
make room-verify
```

The target checks the crate, builds the native executable and WebAssembly module, and runs Python, native Rust and headless Chromium in sequence. The Chromium worker fetches the fixture from the benchmark’s loopback server and sends the result to the page. Playwright clicks the responsiveness button during the workload. The page records trusted clicks and animation frames against the worker's render interval. The target requires both on each fixture.

The two Rust hosts use the same benchmark input packet. It contains a little-endian `u32` processor identifier (0 for reflections and 1 for the late tail), a `u32` frame count, the applicable room settings as binary64 values, then mono or planar stereo binary64 input. The reflection settings carry source, listener, absorption, order and delays. The tail settings carry decay times, filter cutoffs, delays and room size. The capture format and comparison operate on individual room calls. The Rust interface takes prepared samples and room settings and returns planar stereo samples.

## Measurement

Run each fixture in a fresh process on the same machine for each target, with three timed passes and no concurrent renders. Time the DSP from decoded input through completed floating-point output. Keep tool startup, fixture preparation and output transfer outside that interval. Native and Python peak resident memory include their runtimes and prepared fixtures. The browser reports linear memory high water and the sampled sum of RSS across the Chromium process tree during the test. That sum includes the browser and may count shared pages more than once.

## Python baseline

Measured from mixer code at `9110c410af5d381ee72c31edb449dc7d65fcba94` on Linux x86-64 (AMD EPYC 9V45) with CPython 3.13.5. The process peak covers the Python runtime, loaded inputs and DSP outputs. It is a baseline for this replay procedure.

| Fixture | Room calls | Wall time per run (s) | Median (s) | Peak RSS (MiB) |
| --- | --- | --- | ---: | ---: |
| Row Home, 10.000 s | Voice and harp reflections, chapel tail | 3.144, 3.299, 3.300 | 3.299 | 254.9 |
| Danny Boy, 7.978 s | Longer room-change tail, voice reflections, chapel tail | 2.937, 2.815, 2.843 | 2.843 | 237.5 |

The Danny Boy passage is line 12, “And kneel and say an Ave there for me”. Its room-change onset is placed at the start of the excerpt to exercise the longer tail throughout the fixture.

The replay matched the captured mixer output sample for sample in all six stereo returns. The gate rejected a one-frame shift, swapped channels, a non-finite sample, a single sample spike, a sustained low-level error in an otherwise silent window and a truncated output.

| Fixture | SHA-256 of capture manifest |
| --- | --- |
| Row Home | `529e56eeab6fb3390a3183513a5fe4dae8fe6bad9f6e52dadc3ccd49101bf2a2` |
| Danny Boy | `74423066e3bdad924240d9d5a0149d60603780a6f3abce57d6552f5c61d38a0b` |


## Cross-target results

Measured in the same run on the Linux x86-64 host above, using release builds and headless Chromium 159.0.8154.6. Times cover the room processor alone.

| Fixture | Host | Room wall times (ms) | Median (ms) | Process or browser tree RSS (MiB) | Wasm linear memory (MiB) |
| --- | --- | --- | ---: | ---: | ---: |
| Row Home | Python | 3,323, 2,893, 2,956 | 2,956 | 254.6 | |
| Row Home | Native Rust | 55.5, 55.8, 57.6 | 55.8 | 35.3 | |
| Row Home | Chromium worker | 113.9, 49.4, 49.3 | 49.4 | 770.3 | 41.9 |
| Danny Boy | Python | 2,672, 2,752, 2,872 | 2,752 | 237.5 | |
| Danny Boy | Native Rust | 85.9, 63.5, 61.5 | 63.5 | 34.5 | |
| Danny Boy | Chromium worker | 90.2, 62.6, 55.3 | 62.6 | 792.4 | 36.8 |

Both builds passed the parity gate on every call. The largest sample error was `8.327e-17` full scale and the largest window RMS error was `3.679e-12` times its permitted limit. All three late-reverb returns matched Python sample for sample. Chromium recorded 15 animation frames during Row Home and 13 during Danny Boy, and handled a trusted click during each workload.

## Next renderer slice

The [dry vocal synthesis benchmark](vocal-parity.md) compares Python with native Rust and a browser worker at the floating-point output of one phrase.
