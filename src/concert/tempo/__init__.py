"""Resolve positions in eighth notes against one performance tempo map."""

from bisect import bisect_left
from collections.abc import Iterable
from dataclasses import dataclass
from typing import Self


@dataclass(frozen=True)
class TempoMap:
    """A piecewise-linear map whose knots mark changes in performed tempo."""

    positions: list[float]
    times: list[float]

    @classmethod
    def from_spans(cls, spans: Iterable[tuple[float, float]]) -> Self:
        """Accumulate consecutive spans of (eighth notes, elapsed seconds)."""
        positions = [0.0]
        times = [0.0]
        for beats, duration in spans:
            positions.append(positions[-1] + beats)
            times.append(times[-1] + duration)
        return cls(positions, times)

    def at(
        self, position: float, *, origin: float = 0.0, precision: int | None = None
    ) -> float:
        """Interpolate at a metric offset from an origin, optionally rounding knots."""
        i = bisect_left(
            self.positions, origin + position, lo=1, hi=len(self.positions) - 1
        )
        a, b = self.positions[i - 1 : i + 1]
        start, end = self.times[i - 1 : i + 1]
        if precision is not None:
            start, end = round(start, precision), round(end, precision)
        if position == b - origin:
            return end
        return start + (end - start) * (position - (a - origin)) / (b - a)
