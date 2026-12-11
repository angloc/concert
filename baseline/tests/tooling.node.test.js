import { expect, test } from "vitest";
import baseline from "../eslint.config.js";
import verification from "../vitest.config.mjs";

test("selects Baseline rules and the separate JavaScript coverage floor", () => {
  expect(baseline[0].rules["baseline-js/use-baseline"]).toEqual([
    "error",
    expect.objectContaining({ available: 2025 }),
  ]);
  expect(verification.test.coverage.thresholds.statements).toBe(95);
});
