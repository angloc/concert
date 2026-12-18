use concert_harp::Request;

fn header(notes: u32, strings: u32) -> Vec<u8> {
    let mut bytes = b"HARP".to_vec();
    bytes.extend(
        [4_u32, notes, 0, strings]
            .into_iter()
            .flat_map(u32::to_le_bytes),
    );
    bytes.extend([0.0_f64; 15].into_iter().flat_map(f64::to_le_bytes));
    bytes
}

fn pluck(count: u32, noise: u32) -> Vec<u8> {
    let mut bytes = header(1, 0);
    bytes.extend(0_i32.to_le_bytes());
    bytes.extend([0.5_f64; 2].into_iter().flat_map(f64::to_le_bytes));
    bytes.extend([count, 0, 0].into_iter().flat_map(u32::to_le_bytes));
    bytes.extend(0.6_f64.to_le_bytes());
    bytes.extend(noise.to_le_bytes());
    bytes
}

#[test]
fn empty_arrangement_preserves_the_stereo_clock() {
    let result = Request::decode(&header(0, 0)).ok().unwrap().render();
    assert_eq!(result, [vec![0.0; 4], vec![0.0; 4]]);
}

#[test]
fn rejects_partial_or_trailing_data() {
    let mut trailing = header(0, 0);
    trailing.push(0);
    for (data, expected) in [
        (b"HARP".to_vec(), "truncated harp request"),
        (trailing, "unexpected data after harp request"),
        (pluck(10, 1), "truncated harp samples"),
    ] {
        assert_eq!(Request::decode(&data).err(), Some(expected));
    }
}

#[test]
fn rejects_empty_strings_and_non_finite_parameters() {
    let mut sympathetic = header(0, 1);
    sympathetic.extend(0_u32.to_le_bytes());
    let mut no_delay = pluck(10, 0);
    no_delay.extend(0_u32.to_le_bytes());
    let mut non_finite = header(0, 0);
    non_finite[20..28].copy_from_slice(&f64::NAN.to_le_bytes());
    for (data, expected) in [
        (non_finite, "non-finite harp parameter"),
        (pluck(0, 0), "empty harp pluck"),
        (sympathetic, "empty sympathetic string delay"),
        (no_delay, "empty harp string delay"),
    ] {
        assert_eq!(Request::decode(&data).err(), Some(expected));
    }
}
