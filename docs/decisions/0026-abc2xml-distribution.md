# 0026: Run the upstream abc2xml command

## Status

Accepted

## Context

[Decision 0016](0016-score-format.md) selects abc2xml for ABC. The single-maintainer PyPI wrapper `abc-xml-converter` was last released in June 2024 and pins an old setuptools release. The upstream repository has newer maintenance and contains a standalone Python script under GPL-3.0-only. The wrapper's LGPL metadata describes a different distribution. The published `abcforge` wheel bundles xml2abc, which converts in the other direction.

music21's own ABC importer lost lyrics and notation in the [score-format trials](../knowledge/description/score-format.md). Partitura uses the Apache 2.0 licence and can read and write MusicXML. It supplies no ABC import path, and music21 covers MusicXML pitches, syllables and tempo with the selected converter. The Python standard library supplies XML handling and no specialised notation interpretation.

## Decision

Keep the unmodified upstream abc2xml script and its licence at a pinned commit in `vendor/abc2xml/`. Invoke it as a separate program over standard input and output. Keep the MIT licence for Concert's own code. The deliverable HTML contains the rendered performance and contains no converter code. Pin music21 in the development environment.

## Consequences

The [score module](https://github.com/angloc/concert/tree/a0a7c72dcdaa319f21e4c60430808b305547c2a3/src/concert/score) owns the converter boundary and preserves written harmony spellings and harp harmonic marks through the conversion. The provenance file alongside the script identifies the exact upstream revision.
