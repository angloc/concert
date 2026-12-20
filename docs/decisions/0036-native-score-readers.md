# 0036: Read both score formats into the same metric model

## Status

Proposed

## Context

[Decision 0016](0016-score-format.md) specifies the ABC conversion route, the common metric model and MusicXML export. [Decision 0034](0034-rust-application-runtime.md) requires native and offline hosts to run without a Python interpreter. The [reader comparison](../knowledge/description/score-format.md#native-reader-comparison) found timing collisions, changes to written durations and lost breath marks. A successful parse alone cannot guarantee musical fidelity.

## Decision

Replace the conversion route in 0016 when the new readers pass the reference comparisons. Retain its authoring formats, partwise MusicXML export and common internal model. Keep the existing Python path available for comparison and export until its replacement is verified.

- Extend Concert's ABC reader into a direct reader with source spans, exact lengths and explicit diagnostics. Reuse pitch, accidental, tie and decoration rules where the fixtures confirm them. Reuse Concert's [harmony rules](0017-chord-symbols.md). The tested ABC library cannot supply original lengths reliably. The duet-abc 0.4.0 manifest requires Rust 1.100, beyond the pinned toolchain.
- Trial quick-xml for MusicXML and container manifests. Keep document order and source positions. Handle the partwise structure and measure cursor in Concert. Accept conventional external document type declarations without fetching external resources. Reject unsupported entity definitions, unsupported notation and malformed input with locations.
- Trial zip 8.6.0 with default features disabled and the Rust DEFLATE backend. Verify maintained alternatives and advisories again before adoption. Limit archive members and inflated bytes, read the declared rootfile in memory and reject missing or ambiguous references. The comparison harness assumes trusted inputs and is unsuitable for application imports.

## Consequences

The score module owns both readers, their diagnostics and the translation into exact metric events. The engine, editor and native command consume the same model. Keep source locations separate from musical equality. Preserve enough notation for MusicXML export. Document a supported subset and test negative examples before switching callers.

Rust's standard library and Concert's existing application dependencies do not provide XML or ZIP readers. The isolated comparison pins MIT-licensed candidates, with roxmltree also available under Apache-2.0. Their MIT terms are compatible with Concert's MIT licence. The typed musicxml release tested dates from 2024, abc-parser from 2025 and the XML and ZIP candidates from 2026. The proposal adds no application dependency. Review transitive licences, maintenance, Wasm imports and size for the final feature set.
