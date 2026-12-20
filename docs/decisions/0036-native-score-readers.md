# 0036: Read both score formats into the same metric model

## Status

Proposed

## Context

[Decision 0016](0016-score-format.md) specifies the ABC conversion route, the common metric model and MusicXML export. [Decision 0034](0034-rust-application-runtime.md) requires native and offline hosts to run without a Python interpreter. The [reader comparison](../knowledge/description/score-format.md#native-reader-comparison) found timing collisions, changes to written durations and lost breath marks. A successful parse alone cannot guarantee musical fidelity.

## Decision

Replace the conversion route in 0016 when the new readers pass the reference comparisons. Retain its authoring formats, partwise MusicXML export and common internal model. Keep the existing Python path available for comparison and export until its replacement is verified.

- Extend Concert's ABC reader into a direct reader with source spans, exact lengths and explicit diagnostics. Reuse pitch, accidental, tie and decoration rules where the fixtures confirm them. Reuse Concert's [harmony rules](0017-chord-symbols.md). The tested ABC library cannot supply original lengths reliably. The duet-abc 0.4.0 manifest requires Rust 1.100, beyond the pinned toolchain.
- Use roxmltree for the score and manifest. Its borrowed nodes retain source ranges, document order and sibling context. Bounded input and node counts make a tree practical. The quick-xml trial preserved events too, but required a separate stack and attribute handling. The typed reader lost breath marks. Permit external document type declarations without fetching external resources. Reject internal entity declarations.
- Use rawzip to iterate over the central directory without collecting unbounded entries. Read the manifest and named score in memory with size and integrity checks. Use flate2 with zlib-rs for DEFLATE. The zip 8 experiment predates fixes listed in RustSec advisories RUSTSEC-2026-0367 through 0369, 0429 and 0545 through 0548. The zip 9 trial required JavaScript imports. Neither is an application dependency.

## Consequences

The [score module](../../crates/engine/src/score/) owns both readers, their diagnostics and the translation into exact events. The native and offline catalogues share that model. Keep source locations separate from musical equality. Preserve the original documents for export. Document the [supported subset](../knowledge/description/score-format.md#direct-musicxml-input) and test negative examples before switching callers.

The standard library and existing application dependencies lack XML and ZIP readers. The locked additions are roxmltree and flate2 (MIT or Apache-2.0), rawzip (MIT) and zlib-rs (Zlib). These terms permit distribution with Concert. RustSec database revision `c5d0516` listed no applicable advisory for these four versions. Recheck the dependencies and the absence of Wasm imports when changing the reader.
