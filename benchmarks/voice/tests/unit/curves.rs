use super::*;

#[test]
fn samples_damped_moves_and_held_envelopes() {
    let times = [0.0, 0.5, 1.0, 2.0, 3.0];
    let moves = Curve::Moves(0.0, vec![[0.5, 1.0, 1.0, 0.1]]).sample(&times);
    assert_eq!(moves[0..2], [0.0, 0.0]);
    assert!((moves[2] - (1.0 - 6.0 * (-5.0_f64).exp())).abs() < 1e-15);
    assert_eq!(moves[3..], [1.0, 1.0]);
    let bumps = Curve::Bumps(2, 0.0, vec![[0.0, 1.0, 2.0, 3.0, 0.8, 2.2]]);
    assert_eq!(bumps.sample(&times), [0.0, 0.4, 0.8, 0.8, 0.0]);
}
