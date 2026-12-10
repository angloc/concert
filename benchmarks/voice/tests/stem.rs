use concert_voice::render_stem;

#[test]
fn preserves_the_requested_clock_for_a_window_without_vocals() {
    let mut packet = b"STEM".to_vec();
    for value in [(-4_i32) as u32, 8, 0, 0] {
        packet.extend(value.to_le_bytes());
    }
    let stem = render_stem(&packet).ok().unwrap();
    assert_eq!(stem.first, -4);
    assert_eq!(stem.samples, [0.0; 8]);
}

#[test]
fn rejects_a_truncated_stem() {
    assert!(render_stem(b"STEM").is_err());
}

#[test]
fn rejects_data_after_the_last_stem_phrase() {
    let mut packet = b"STEM".to_vec();
    for value in [0_u32, 8, 0, 0, 1] {
        packet.extend(value.to_le_bytes());
    }
    assert_eq!(
        render_stem(&packet).err(),
        Some("unexpected data after stem phrases"),
    );
}
