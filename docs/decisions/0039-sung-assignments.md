# 0039: Map a performance onto the written lyric

## Status

Proposed

## Context

The [existing editor](../knowledge/performance/sung-words.md) addresses syllables by their written order. A contraction can leave two written positions pointing to one sound. Splitting a syllable can require two sets of controls on one note. Replacing the written list would invalidate later edits and cue references. Saving the final sound alone would lose the original readings needed to reverse a join.

## Decision

Keep the written score and its exact positions intact. Give each performance a reversible mapping from written occurrences to sung syllables and their spans of the original notes. Store authored differences, including deliberately neutral values, at their own scope. Preserve the displaced assignments and overrides as part of the mapping. Keep the [stress decision](0037-sung-word-stress.md) independent of emphasis and the [inheritance rules](0035-performance-defaults.md) applicable at each scope.

## Consequences

The [performance map](../knowledge/performance/performance-map.md) owns alignment in the shared engine. Both hosts resolve the same candidate before committing. A change in syllable count requires an explicit mapping. A within-syllable vowel transition does not. The portable document must retain enough information to reverse a mapping without browser history. The browser can recover a working copy separately.
