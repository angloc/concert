//! Written time remains exact until the performance clock is chosen.
use concert_engine::score::*;

fn q(s: &str) -> Fraction {
    s.parse().unwrap()
}

#[test]
fn thirds_and_overflow() {
    let third = Fraction::new(1, 3).unwrap();
    assert_eq!(
        third
            .add_checked(third)
            .unwrap()
            .add_checked(third)
            .unwrap(),
        q("1")
    );
    assert_ne!(third, q("100000000/300000001"));
    assert_eq!(q("1").sub_checked(third).unwrap(), q("2/3"));
    assert_eq!(q("2/3").mul_checked(q("3/2")).unwrap(), q("1"));
    assert_eq!(q("-1/3").add_checked(q("1")).unwrap(), q("2/3"));
    assert!(Fraction::new(1, 0).is_err());
    for invalid in [
        "1/0", "2/4", "3/1", "01", "+2", "0/3", "-0", "1/-2", " 2", "1/2/3", "",
    ] {
        assert!(invalid.parse::<Fraction>().is_err(), "{invalid}");
    }
    let large = q("9223372036854775807");
    assert!(large.add_checked(q("1")).is_err());
    assert!(large.mul_checked(q("2")).is_err());
    assert!(q("-9223372036854775808").sub_checked(q("1")).is_err());
}

fn bar(label: &str, duration: &str) -> Located<Bar> {
    Located::new(
        Bar {
            label: label.into(),
            duration: q(duration),
            implicit: label == "0",
        },
        Span::new("offsets.musicxml", 0..1).unwrap(),
    )
}

#[test]
fn offsets_are_relative_to_the_written_occurrence() {
    let clock = Clock::new(vec![bar("0", "1/3"), bar("12a", "2"), bar("12a", "2")]).unwrap();
    let position = clock.position("12a#1:2/3").unwrap();
    assert_eq!(clock.anchor(position).unwrap(), "12a#1:2/3");
    assert_eq!(clock.time(position).unwrap(), q("1"));
    assert_eq!(
        clock.time(clock.position("12a#2:0").unwrap()).unwrap(),
        q("7/3")
    );
    assert_eq!(
        clock.time(clock.position("12a#2:2").unwrap()).unwrap(),
        q("13/3")
    );
    for invalid in [
        "12a:1", "12a#0:1", "12a#3:1", "0#1:0", "0:1/3", "12a#1:2", "12a#2:3", "12a#1:-1", "0",
        "0:0/2",
    ] {
        assert!(clock.position(invalid).is_err(), "{invalid}");
    }
    assert!(clock.position("12a:0").unwrap_err().contains("ambiguous"));
    assert!(
        clock
            .anchor(Position {
                bar: 3,
                beat: q("0")
            })
            .is_err()
    );
    assert!(Clock::new(vec![]).is_err());
    assert!(Clock::new(vec![bar("A", "-1")]).is_err());
    assert!(Clock::new(vec![bar("1", "1"), bar("1", "1"), bar("1#2", "1")]).is_err());
}

#[test]
fn source_ranges_do_not_change_musical_equality() {
    let a = Span::new("verse.abc", 2..4).unwrap();
    assert_eq!(a.text("a ó!"), Some("ó"));
    assert!(a.text("a €!").is_none());
    assert!(a.text("a").is_none());
    assert_eq!(
        Located::new("ó", a),
        Located::new("ó", Span::new("score.mxl!/notes.xml", 20..22).unwrap())
    );
    assert!(Span::new("x", std::ops::Range { start: 5, end: 2 }).is_err());
}

fn at<T>(value: T) -> Located<T> {
    Located::new(value, Span::new("model.txt", 0..1).unwrap())
}

// A projection of the three Python reference readings, never a notation parser.
fn fixtures() -> Vec<Score> {
    let mut scores = Vec::new();
    for source in include_str!("../../../benchmarks/score-readers/model.txt")
        .split("score|")
        .skip(1)
    {
        let mut chunks = source.split("part|");
        let (_, title) = chunks.next().unwrap().trim_end().split_once('|').unwrap();
        let mut parts = Vec::new();
        for chunk in chunks {
            let mut lines = chunk
                .lines()
                .map(|line| line.split('|').collect::<Vec<_>>())
                .peekable();
            let header = lines.next().unwrap();
            let mut bars = vec![];
            while let Some(row) = lines.next_if(|r| r[0] == "bar") {
                let label = row[1].split(['#', ':']).next().unwrap();
                bars.push(at(Bar {
                    label: label.into(),
                    duration: q(row[2]),
                    implicit: row[3] == "1",
                }));
            }
            let clock = Clock::new(bars).unwrap();
            let mut notes: Vec<Located<Note>> = vec![];
            let mut marks = vec![];
            let mut chords = vec![];
            for r in lines {
                if r[0] == "lyric" {
                    notes.last_mut().unwrap().value.lyrics.push(at(Lyric {
                        verse: r[1].into(),
                        text: r[2].into(),
                        syllabic: match r[3] {
                            "" => None,
                            "single" => Some(Syllabic::Single),
                            _ => panic!(),
                        },
                        extend: link(r[4]),
                    }));
                    continue;
                }
                let position = clock.position(r[1]).unwrap();
                assert_eq!(clock.anchor(position).unwrap(), r[1]);
                if r[0] != "chord" {
                    assert_eq!(clock.time(position).unwrap(), q(r[2]));
                }
                match r[0] {
                    "note" => notes.push(at(Note {
                        position,
                        duration: q(r[3]),
                        pitch: if r[4] == "rest" {
                            Pitch::Rest
                        } else {
                            Pitch::Pitched {
                                midi: q(r[4]),
                                spelling: r[5].into(),
                            }
                        },
                        tie: link(r[6]),
                        voice: r[7].into(),
                        staff: r[8].parse().unwrap(),
                        hidden: r[9] == "1",
                        lyrics: vec![],
                    })),
                    "mark" => marks.push(at(Mark {
                        position,
                        kind: r[3].into(),
                        value: r[4].into(),
                        staff: r[5].parse().unwrap(),
                        end: None,
                        voice: None,
                        pitch: None,
                    })),
                    "chord" => chords.push(at(Chord {
                        position,
                        symbol: r[2].into(),
                        root: r[3].parse().unwrap(),
                        bass: r[4].parse().unwrap(),
                        staff: r[5].parse().unwrap(),
                        pitch_classes: r[6..].iter().map(|x| x.parse().unwrap()).collect(),
                    })),
                    _ => panic!(),
                }
            }
            parts.push(Part {
                id: header[0].into(),
                name: header[1].into(),
                clock,
                notes,
                marks,
                chords,
            });
        }
        scores.push(Score {
            title: title.into(),
            parts,
        });
    }
    scores
}

fn link(s: &str) -> Option<Link> {
    match s {
        "" => None,
        "start" => Some(Link::Start),
        "stop" => Some(Link::Stop),
        _ => panic!(),
    }
}

#[test]
fn independently_written_duets_and_offsets() {
    let [abc, xml, keys]: [Score; 3] = fixtures().try_into().unwrap();
    assert_eq!(abc.title, xml.title);
    assert_eq!(abc.parts.len(), 2);
    assert_eq!(xml.parts.len(), 2);
    assert_eq!(keys.parts.len(), 1);
    assert!(abc.parts[0].notes[2].value.lyrics[0].value.extend == Some(Link::Stop));
    assert!(xml.parts[0].notes[2].value.lyrics.is_empty());
    for (a, b) in abc.parts.iter().zip(&xml.parts) {
        assert_eq!(a.clock, b.clock);
        assert_eq!(a.name, b.name);
        assert_eq!(a.chords, b.chords);
        // ABC supplies a key for the bass too. Compare the shared directions.
        let directions = |p: &Part| {
            let mut marks = p.marks.clone();
            marks.retain(|m| m.value.kind != "key");
            for m in &mut marks {
                if m.value.kind == "tempo" {
                    m.value.value = m.value.value.trim_end_matches(".00").to_owned();
                }
            }
            marks.sort_by(|a, b| a.value.kind.cmp(&b.value.kind));
            marks
        };
        assert_eq!(directions(a), directions(b));
        let words = a.words().unwrap();
        let mut other = b.words().unwrap();
        for word in &mut other {
            word.part.clone_from(&a.id);
        }
        assert_eq!(words, other);
        let strip = |p: &Part| {
            let mut notes = p.notes.clone();
            for n in &mut notes {
                n.value.lyrics.clear()
            }
            notes
        };
        assert_eq!(strip(a), strip(b));
    }
    let song = &abc.parts[0];
    assert_eq!(song.chords[0].value.symbol, "Cadd9");
    let words = song.words().unwrap();
    assert_eq!(
        words.iter().map(|w| w.text.as_str()).collect::<Vec<_>>(),
        ["Go", "on", "home"]
    );
    assert_eq!(words[1].syllables[0].notes, [1, 2]);
    let p = &keys.parts[0];
    assert!(p.clock.bars()[0].value.implicit);
    assert_eq!(p.notes[1].value.position, p.notes[2].value.position);
    assert_eq!(p.notes[4].value.staff, 2);
    assert_eq!(p.marks[1].value.value, "ff");
}

#[test]
fn guide_is_separate_from_written_words_and_assignments() {
    use Syllabic::*;
    let mut p = fixtures().remove(1).parts.remove(0);
    for (n, (text, syllabic)) in
        p.notes
            .iter_mut()
            .zip([("Cal", Begin), ("i", Middle), ("for", Middle), ("nia", End)])
    {
        n.value.tie = None;
        n.value.lyrics = vec![at(Lyric {
            verse: "1".into(),
            text: text.into(),
            syllabic: Some(syllabic),
            extend: None,
        })];
    }
    p.notes[0].value.lyrics.push(at(Lyric {
        verse: "2".into(),
        text: "Été!".into(),
        syllabic: None,
        extend: Some(Link::Start),
    }));
    for (i, extend) in [(1, Link::Continue), (2, Link::Stop)] {
        p.notes[i].value.lyrics.push(at(Lyric {
            verse: "2".into(),
            text: String::new(),
            syllabic: None,
            extend: Some(extend),
        }));
    }
    let words = p.words().unwrap();
    assert_eq!(words[1].text, "Été!");
    assert_eq!(words[1].syllables[0].notes, [0, 1, 2]);
    let word = &words[0];
    assert_eq!(word.text, "California");
    let mut guide = vec![Reading::default(); 4];
    guide[0].stress = Some(Stress::Secondary);
    guide[1].stress = Some(Stress::Unstressed);
    guide[2].stress = Some(Stress::Primary);
    guide[3].connection = Some(Connection::Glide);
    assert_ne!(guide[1], Reading::default());
    assert_eq!(word.align(&guide).unwrap()[2].0.notes, [2]);
    guide.push(Reading::default());
    assert!(word.align(&guide).is_err());
    assert_eq!(p.words().unwrap(), words);
    p.notes[3].value.lyrics[0].value.syllabic = Some(Middle);
    assert!(p.words().is_err());
    p.notes[0].value.lyrics.clear();
    assert!(p.words().is_err());
    p.notes[1].value.lyrics.remove(0);
    assert!(p.words().is_err());
}

#[test]
fn extension_spans_unmarked_notes_but_skips_other_voices() {
    let mut p = fixtures().remove(0).parts.remove(0);
    p.notes[1].value.tie = None;
    p.notes[2].value.tie = None;
    let mut middle = p.notes[2].clone();
    middle.value.lyrics.clear();
    p.notes.insert(2, middle.clone());
    middle.value.voice = "2".into();
    p.notes.insert(2, middle);
    p.notes[4].value.position = p.clock.position("1:5/2").unwrap();
    p.notes[3].value.duration = q("1/2");
    p.notes[4].value.duration = q("1/2");
    assert_eq!(p.words().unwrap()[1].syllables[0].notes, [1, 3, 4]);
}

#[test]
fn conflicting_verse_assignments_are_located() {
    let mut p = fixtures().remove(0).parts.remove(0);
    let mut extra = p.notes[0].value.lyrics[0].clone();
    extra.value.text = "Other".into();
    p.notes[0].value.lyrics.push(extra);
    let err = p.words().unwrap_err();
    assert!(err.contains("model.txt") && err.contains("verse 1"));
}

#[test]
fn five_written_syllables_need_five_assignments() {
    let mut p = fixtures().remove(0).parts.remove(0);
    p.notes[4].value.pitch = Pitch::Unpitched;
    for (i, text) in ["Cal", "i", "for", "ni", "a"].iter().enumerate() {
        let n = &mut p.notes[i].value;
        n.tie = None;
        n.lyrics = vec![at(Lyric {
            text: text.to_string(),
            verse: "1".into(),
            syllabic: Some(match i {
                0 => Syllabic::Begin,
                4 => Syllabic::End,
                _ => Syllabic::Middle,
            }),
            extend: None,
        })];
    }
    let words = p.words().unwrap();
    let mut guide = vec![Reading::default(); 4];
    assert!(words[0].align(&guide).is_err());
    guide.push(Reading {
        pronunciation: Some("a".into()),
        stress: None,
        connection: Some(Connection::Separate),
    });
    assert_eq!(words[0].align(&guide).unwrap()[4].0.notes, [4]);
    p.notes[1].value.lyrics[0].value.syllabic = None;
    assert!(p.words().is_err());
}
