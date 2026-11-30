# 0028: Preserve the Danny Boy phrasing and chart the played harmony

## Status

Accepted

## Context

Date: 2026-11-30, from the owner's review of I14.

The two verse endings have distinctive written vocal rhythms. The performance also stretches the shared musical clock and can offset individual vocal onsets. Rewriting the rhythms on a regular grid would require retiming the accompaniment and checking beat cues to preserve the accepted performance.

The ABC reading fixture copied the old chord table into both verses. The band plays explicitly authored parts. In verse one's second line, for example, the harp gives the E-flat chord a B-flat bass and plays a ninth over F minor. The legacy chart labels those chords E-flat over G and Fm7.

## Decision

- Keep the written vocal note values at both verse endings in the Danny Boy ABC performing edition. Keep shared timing in the tempo map and singer-specific onset adjustments in the vocal performance.
- Derive the chord symbols for each verse from the existing accompaniment. Check the arrangement comments against the played parts. Represent structural harmony, bass inversions and clear suspensions in the chart. Leave passing notes and brief overlaps in the parts.
- The production ABC supplies the chord symbols for score checking. Preserve the actual accompaniment through I14 and compare it with the pinned I13 reference.

## Consequences

The Danny Boy score in `songs/danny-boy/` holds the written melody and chord line. The performance supplies the timing. I15 migrates the actual instrumental voicings and notes into arrangement scores.
