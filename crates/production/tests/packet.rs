use concert_production::Request;

fn result(packet: &[u8]) -> &'static str {
    match Request::decode(packet) {
        Ok(_) => panic!("accepted malformed production packet"),
        Err(error) => error,
    }
}

#[test]
fn rejects_bad_header_and_clock() {
    assert_eq!(result(b"CP"), "invalid production packet");
    assert_eq!(result(b"CP01"), "truncated production packet");
    for frames in [0_u32, 240 * 44100 + 1] {
        let mut packet = b"CP01".to_vec();
        packet.extend(frames.to_le_bytes());
        assert_eq!(result(&packet), "invalid production duration");
    }
}

#[test]
fn rejects_non_finite_filter_settings() {
    let mut packet = b"CP01".to_vec();
    packet.extend(44_100_u32.to_le_bytes());
    packet.extend([0; (2 + 624) * 4]);
    packet.extend(f64::NAN.to_le_bytes());
    assert_eq!(result(&packet), "non-finite production setting");
}
