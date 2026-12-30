# Score reader comparison

The historical commands below require the [last checkout with the Python application](https://github.com/angloc/concert/tree/a0a7c72dcdaa319f21e4c60430808b305547c2a3).

This is an isolated Cargo workspace for the [reader investigation](../../docs/knowledge/description/score-format.md#native-reader-comparison). The application has its own lock file. Its [direct readers](../../docs/knowledge/description/score-format.md#direct-musicxml-input) share roxmltree with this probe. Only run the probe on this fixed corpus. It reads whole archives and deliberately tries permissive parsers.

Run from the repository root with the pinned Rust toolchain and the project's Python and Node environments. The Python environment supplies music21's examples. The comparison reads those files locally without redistributing them.

```bash
set -eu
export CARGO_TARGET_DIR="$PWD/build/probe"
probe=benchmarks/score-readers
manifest=$probe/Cargo.toml
cargo build --locked --manifest-path "$manifest"
uv run --locked python "$probe/compare.py" > build/readers.txt
diff -u "$probe/expected.txt" build/readers.txt
cargo build --locked --release --manifest-path "$manifest" --target wasm32-unknown-unknown
bach=$(uv run --locked python -c 'import pathlib, music21; print(pathlib.Path(music21.__file__).parent / "corpus/bach/bwv66.6.mxl")')
node "$probe/offline.mjs" "$CARGO_TARGET_DIR/wasm32-unknown-unknown/release/score-readers.wasm" "$bach" 165
```

To repeat the ZIP 9 comparison, add `--features zip9` to the Wasm build and repeat the Node command. The zero-import assertion is expected to fail. Rebuild without the feature to restore the default.

## Reading the results

Each row identifies a source. For ABC, the first three fields report the tune count, the abc-parser round trip through its writer and the existing Rust reader's result per declared voice. The latter compares bar, beat, duration, MIDI pitch or rest and outgoing tie on each event against Concert's Python model. The exact binary float is compared with the written fraction. It does not check the other fields. The collision control compares the syntax trees of two different durations.

Each ABC row then has two groups of three fields for Concert's XML export and the same bytes in a deflated archive with a nested rootfile. Python must read both back identically. Independent XML and MXL rows have one group.

1. **Model** uses the musicxml crate's reader and writer, then compares the Python Score including part order, identifiers, bars, notes, verses, harmony and marks. Source XML bytes are excluded. A difference can arise on either side of the Rust round trip. `tempo-format` means only the numeric spelling changed. Other differences list changed fields and any missing mark kinds.
2. **Tree** checks roxmltree's element names in document order and checks the delimiters of the source ranges. `needs-dtd` means default parsing failed and the same check passed with DTD processing enabled.
3. **Stream** repeats the element comparison using quick-xml and the start tag ranges. ZIP 8.6 and roxmltree read the container manifest for both low-level probes. Neither element check interprets music.

`same` means agreement for that column only. `reject` means the candidate returned an error. A crash or timeout stops the experiment. The snapshot records observed shortcomings, never an acceptance target for the eventual implementation. Review changes against the hand-written cases and pinned source revision before replacing it.

## Shared score model

The [Rust model tests](../../crates/engine/tests/score.rs) use [frozen events](model.txt) from the current Python readers. Reproduce the comparison from the repository root.

```bash
set -eu
probe=benchmarks/score-readers
uv run --locked python "$probe/model.py" | diff -u "$probe/model.txt" -
cargo test --locked -p concert-engine --test score
```

The pipe-separated rows are test data for these three inputs only. Each note and mark records both its anchor and the independent elapsed time in quarter notes. Rust reconstructs each part's clock from the unqualified labels and durations. It checks the anchors and times, including the negative direction offset, pickup and second staff in `offsets.musicxml`.

The two duet files were written independently. Match parts by order and name because the ABC converter prefixes their identifiers. Compare notes, ties, chords, metre, tempo, dynamics and sung assignments. ABC explicitly extends “on” over the tied D. MusicXML supplies only the tie. Keep those source differences, the different tempo and key spellings and the omitted key on the MusicXML bass. This checks the representation before the native readers supply events.
