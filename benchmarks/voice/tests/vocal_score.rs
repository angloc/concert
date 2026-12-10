use concert_voice::score::read_vocal_part;

#[test]
fn row_home_places_syllables_on_the_written_clock() {
    let score = read_vocal_part(include_str!("../../../songs/row-home/score.abc"), "V").unwrap();
    assert_eq!(score.metre, (3, 4));
    assert_eq!(score.quarter_bpm, 90.0);
    let sung: Vec<_> = score.notes.iter().filter(|n| n.midi.is_some()).collect();
    assert_eq!(sung.len(), 6);
    assert_eq!((sung[0].start, sung[0].bar, sung[0].beat), (3.0, 2, 0.0));
    assert_eq!((sung[0].midi, sung[0].lyric), (Some(64), Some("Row")));
    assert_eq!(sung[0].decorations, ["mp"]);
    assert_eq!((sung[5].start, sung[5].duration), (11.0, 1.0));
}

#[test]
fn bundled_vocal_scores_are_readable() {
    for (source, part) in [
        (include_str!("../../../songs/danny-boy/score.abc"), "V"),
        (
            include_str!("../../../songs/leaving-of-liverpool/score.abc"),
            "V",
        ),
        (include_str!("../../../songs/wild-rover/score.abc"), "V"),
        (
            include_str!("../../../songs/wild-rover/arrangements/choir.abc"),
            "T",
        ),
        (
            include_str!("../../../songs/wild-rover/arrangements/choir.abc"),
            "B",
        ),
        (
            include_str!("../../../songs/wild-rover/arrangements/choir.abc"),
            "L",
        ),
    ] {
        let score = read_vocal_part(source, part).unwrap();
        assert!(score.notes.iter().any(|note| note.lyric.is_some()));
    }
}

#[test]
fn accidentals_reset_at_the_bar_and_lengths_use_the_written_unit() {
    let abc = "C:Traditional\nM:3/4\nL:1/8\nQ:3/8=80\nK:G\n[V:S] =F F3/2 | F/ !p!G,- |]";
    let score = read_vocal_part(abc, "S").unwrap();
    assert_eq!(score.quarter_bpm, 120.0);
    let notes = &score.notes;
    assert_eq!(
        [notes[0].midi, notes[1].midi, notes[2].midi],
        [Some(65), Some(65), Some(66)]
    );
    assert_eq!((notes[1].duration, notes[2].duration), (0.75, 0.25));
    assert_eq!(notes[3].midi, Some(55));
    assert!(notes[3].tied_forward);
    assert!(read_vocal_part(abc, "missing").is_err());
}
