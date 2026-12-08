# 0030 Named production resources

## Status

Accepted

## Context

A song or voice supplied by a user can live outside the Concert checkout. The same written part may be performed by several singers or instrumentalists, each with different entrances and stage placement. Existing single-singer productions have established timing and release media.

## Decision

Resolve explicit paths at their declaring file. Search CLI roots, then environment roots, then bundled resources for named songs, voice profiles, accents and instrument models. Keep the parts and default section assignments in the song and its arrangement. Put the choice of performer, stage position and variation in the production. Plan the backing voices and band using the lead's metric clock.

## Consequences

The production module owns resolution and the cast. The performance renderer owns orchestration and hands separately positioned tracks to the mixer. Both the named and legacy definitions feed the existing score and synthesis stages, so release builds keep their established input semantics.
