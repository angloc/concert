use super::{db, master, peak};

#[test]
fn limits_a_transient_after_loudness_normalisation() {
    let identity = [[1.0, 0.0, 0.0, 0.0, 0.0]; 2];
    let kernels = [[0.0; 24]; 3];
    let mut left = vec![0.01; 44_100];
    left[22_050] = 1.0;
    let mut channels = [left, vec![0.01; 44_100]];

    master(
        &mut channels,
        &identity,
        &identity,
        &kernels,
        -16.0,
        Some([40_000, 44_000]),
    );

    assert!(peak(&channels, &kernels) <= db(-1.02));
    assert!(channels[0][22_050] > 0.75);
    assert!(channels[1][21_980] < channels[1][18_000]);
    for channel in channels {
        // The limiter is still releasing after the transient. Check the
        // curved shoulders of the fade with room for its changing gain.
        let relative = |i: usize| channel[i] / channel[40_000];
        assert!((0.82..0.88).contains(&relative(41_000)));
        assert!((0.14..0.18).contains(&relative(43_000)));
        assert_eq!(channel[44_000], 0.);
    }
}
