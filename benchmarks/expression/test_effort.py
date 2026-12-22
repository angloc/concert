"""Check the independent effort screen with invented observations."""

from effort import contrasts


def test_pairs():
    """Keep only exact counterparts, screening note, pitch and duration mismatches."""
    data = {}
    for index, changes in enumerate(
        (
            {},
            {"n_sound": 6},
            {"f0_median_hz": 240},
            {"total_duration_s": 9, "duration_s": 9},
            {"duration_s": 8},
            {},
        )
    ):
        for level in ("forte", "piano"):
            if index == 5 and level == "piano":
                continue
            row = {
                "n_sound": 7,
                "f0_median_hz": 200,
                "total_duration_s": 7,
                "duration_s": 7,
                "centroid_hz": 700,
            }
            if level == "forte":
                row.update(changes, centroid_hz=800)
            data[f"m{index + 1}_arepggios_c_fast_{level}_a"] = row
    assert list(contrasts(data)) == [
        ("m1", "fast", True, 100),
        ("m2", "fast", False, 100),
        ("m3", "fast", False, 100),
        ("m4", "fast", False, 100),
        ("m5", "fast", False, 100),
    ]
