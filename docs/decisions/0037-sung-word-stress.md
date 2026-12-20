# 0037: Keep word stress, emphasis and musical accent independent

## Status

Accepted

## Context

The [lexicon](0006-lexical-sets.md) already records stress. A syllable's spelling alone can mislead a singer. In “bound for California”, the preposition and the stressed part of the place name both read as “for” after punctuation is removed. The melody also gives the unstressed second syllable more time and a higher pitch. Increasing volume cannot correct a divided ending.

## Decision

Preserve the whole word, its syllables and their note assignments. Resolve pronunciation and lexical stress independently of the performer's emphasis and the score's musical accents. Offer an optional pronunciation guide separate from the displayed lyric. Treat syllable division and the movement between vowel sounds as distinct decisions. Derive articulation in the shared engine using the [performance precedence rules](0035-performance-defaults.md).

## Consequences

The score model owns written text and alignment. Diction resolves variants and word stress. Performance turns the result into feasible gestures for each singer and accent. Hosts save explicit choices and display the inherited result. A change to stress can affect several gestures without rewriting notes or dynamic markings. The implementation must test word boundaries and audible results, including cases where the tune and spoken stress disagree.
