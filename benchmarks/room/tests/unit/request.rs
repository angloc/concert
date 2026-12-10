use super::Request;

fn packet(kind: u32, settings: &[f64], audio: &[f64]) -> Vec<u8> {
    kind.to_le_bytes()
        .into_iter()
        .chain(1_u32.to_le_bytes())
        .chain(settings.iter().chain(audio).flat_map(|x| x.to_le_bytes()))
        .collect()
}

#[test]
fn rejects_wrong_header_or_length() {
    for (bytes, message) in [
        (vec![], "missing room header"),
        (packet(2, &[], &[]), "unknown room processor"),
        (packet(0, &[], &[]), "wrong room input length"),
    ] {
        assert_eq!(Request::decode(&bytes).err(), Some(message));
    }
}

#[test]
fn rejects_invalid_room_settings() {
    let early = [0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.3, 3.0, 0.08, 0.0];
    let late = [1.0, 0.5, 4_000.0, 0.1, 0.0, 80.0, 1.0];
    for (bytes, message) in [
        (packet(0, &early, &[1.0]), "invalid reflection settings"),
        (
            packet(1, &late, &[1.0, 0.0]),
            "invalid reverberation settings",
        ),
        (
            packet(0, &[f64::NAN; 10], &[1.0]),
            "non-finite room setting",
        ),
    ] {
        assert_eq!(Request::decode(&bytes).err(), Some(message));
    }
}
