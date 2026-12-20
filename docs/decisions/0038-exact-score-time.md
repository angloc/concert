# 0038: Keep written score time rational

## Status

Accepted

## Context

The [reader comparison](../knowledge/description/score-format.md#native-reader-comparison) showed that rounding can merge distinct positions. Tuplets, changes of divisions and negative direction offsets must agree across hosts before tempo or sampling enters the calculation.

## Decision

Use reduced signed fractions with positive denominators and checked arithmetic for written quarters. Keep the integer representation private. The standard library and existing application dependencies supply no checked rational type. Reuse the Rust num project's num-rational with default features off and num-traits for checked operations. This avoids implementing reduction, comparison and overflow handling locally or bringing in arbitrary precision arithmetic.

## Consequences

[The engine's score clock](../../crates/engine/src/score/time.rs) encapsulates this choice. It reports an error if a value or intermediate operation exceeds signed 64-bit capacity. Both hosts accept the same canonical coordinates. The pinned num crates offer MIT or Apache-2.0 terms compatible with Concert's MIT licence. Review updates together with num-integer and retain the native and WebAssembly checks.
