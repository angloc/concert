use super::*;

#[test]
fn rejects_a_truncated_packet() {
    assert!(render(&[], &[], 0).is_err());
}

fn saved_clock() -> Vec<u8> {
    2_u32
        .to_le_bytes()
        .into_iter()
        .chain(2_u32.to_le_bytes())
        .chain(
            [
                0.0_f64, 4.0, 1.5, 4.0, 0.0, 0.1, 0.2, 0.3, 0.4, 0.5, 0.6, 0.7, 1.0, 2.0, 2.0, 3.0,
                0.0, 2.0, 4.0, 4.0,
            ]
            .into_iter()
            .flat_map(f64::to_le_bytes),
        )
        .collect()
}

#[test]
fn rejects_wrong_scale_and_invalid_timing_edits() {
    let saved = saved_clock();
    for (values, step, error) in [
        (
            [1.0, 2.0, 2.0, 2.0, 2.0, 2.0],
            1,
            "Invalid comparison scale",
        ),
        ([1.0, 2.5, 2.0, 2.0, 2.0, 2.0], 0, "Invalid dynamic marking"),
        (
            [2.0, 2.0, 2.0, 1.0, 2.0, 2.0],
            2,
            "Syllable timings must stay within the phrase and in order",
        ),
        (
            [0.0, 2.0, 2.0, 2.0, 2.0, 2.0],
            3,
            "Syllable timing overlaps another syllable or phrase",
        ),
    ] {
        let edits: Vec<_> = values.into_iter().flat_map(f64::to_le_bytes).collect();
        assert_eq!(render(&saved, &edits, step).err(), Some(error));
    }
}

#[test]
fn rejects_corrupt_saved_clock_and_plan() {
    let mut saved = saved_clock();
    saved[0..4].copy_from_slice(&0_u32.to_le_bytes());
    assert_eq!(
        render(&saved, &[], 2).err(),
        Some("Invalid saved phrase clock")
    );

    let mut saved = saved_clock();
    saved.extend(b"PLAN");
    saved.extend(10_u32.to_le_bytes());
    let edits: Vec<_> = [1.0_f64, 2.0, 2.0, 2.0, 2.0, 2.0]
        .into_iter()
        .flat_map(f64::to_le_bytes)
        .collect();
    assert_eq!(
        render(&saved, &edits, 2).err(),
        Some("truncated phrase plan")
    );
}

#[test]
fn edit_moves_one_syllable_and_preserves_the_other_boundaries() {
    assert_eq!(
        targets(&[1.0, 2.0], &[5.0123, 6.01, 8.0], &[1.0, 2.25], |beat| 4.0
            + beat),
        [5.0123, 6.25, 8.0],
    );
    assert_eq!(map_time(&[1.0, 2.0, 3.0], &[1.0, 2.5, 3.0], 2.5), 2.75);
    assert_eq!(level_at(2.5, &[1.0, 2.5, 3.0], &[0.0, 5.0]), 2.5);
}
