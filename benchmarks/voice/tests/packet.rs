use concert_voice::Request;

fn prepared_header(version: u32) -> Vec<u8> {
    [version, 2, 1, 0, 0, 0, 0]
        .into_iter()
        .chain([0_u32; 624])
        .flat_map(u32::to_le_bytes)
        .collect()
}

#[test]
fn rejects_unsupported_and_incomplete_control_packets() {
    let bad_version = prepared_header(5);
    assert_eq!(
        Request::decode(&bad_version).err(),
        Some("invalid voice packet header"),
    );

    let mut bad_controls = prepared_header(1);
    bad_controls.extend([0_f64; 21].into_iter().flat_map(f64::to_le_bytes));
    assert_eq!(
        Request::decode(&bad_controls).err(),
        Some("truncated voice packet table"),
    );

    let mut non_finite = prepared_header(1);
    non_finite.extend([f64::INFINITY; 21].into_iter().flat_map(f64::to_le_bytes));
    assert_eq!(
        Request::decode(&non_finite).err(),
        Some("non-finite voice packet value"),
    );
}
