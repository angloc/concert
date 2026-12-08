# 0031 Authored score coordinates

## Status

Accepted

## Context

Score diagnostics counted beats from one, performance anchors used zero-based quarter notes, and cue offsets and several interpretation fields used eighth notes. Copying a coordinate into an edit could change its meaning. Existing productions depend on their cue times and on the current renderer's arithmetic.

## Decision

Use the written bar label and an exact zero-based quarter-note offset for referenced score positions. Qualify repeated labels by occurrence in the input. Use quarter notes for metric offsets, with named units for seconds and pitch adjustments. Version the production, performance and cue documents independently and retain a reader for unversioned documents. Word cues and elapsed cues retain their distinct selectors.

## Consequences

The score model owns written coordinates and their display. The performance module converts input units at the document boundary and resolves written cues against the lead's performed clock. The shared internal tempo map remains in eighth-note units. The resolved timeline and the synthesis inputs keep their existing representations.
