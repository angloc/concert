use super::*;

#[test]
fn voice_reflections_have_a_delayed_onset() {
    let settings = Early {
        source: [4.0, 6.0, 1.6],
        listener: [4.0, 4.4, 1.5],
        absorb: 0.22,
        order: 2,
        max_delay: 0.085,
        pre_delay: 0.014,
    };
    let mut impulse = vec![0.0; 4800];
    impulse[0] = 1.0;
    let [left, right] = early(&impulse, &settings);
    for channel in [&left, &right] {
        assert_eq!(channel.len(), impulse.len());
        assert_eq!(channel.iter().position(|&sample| sample != 0.0), Some(859));
    }
}

#[test]
fn chapel_tail_has_the_reference_length_and_onset() {
    let settings = Late {
        t60: 1.95,
        t60_high: 0.80,
        cutoff: 2600.0,
        pre_delay: 0.025,
        tail: 0.1,
        low_cut: 170.0,
        size: 1.0,
    };
    let [left, right] = late(&[1.0], &[0.0], &settings);
    for channel in [&left, &right] {
        assert_eq!(channel.len(), 4411);
        assert_eq!(channel.iter().position(|&sample| sample != 0.0), Some(2525));
    }
}
