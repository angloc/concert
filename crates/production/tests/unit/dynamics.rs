use super::{db, master, peak};

#[test]
fn limits_a_transient_after_loudness_normalisation() {
    let identity = [[1.0, 0.0, 0.0, 0.0, 0.0]; 2];
    let kernels = [[0.0; 24]; 3];
    let mut left = vec![0.01; 44_100];
    left[22_050] = 1.0;
    let mut channels = [left, vec![0.01; 44_100]];

    master(&mut channels, &identity, &identity, &kernels, -16.0);

    assert!(peak(&channels, &kernels) <= db(-1.02));
    assert!(channels[0][22_050] > 0.75);
    assert!(channels[1][21_980] < channels[1][18_000]);
}
