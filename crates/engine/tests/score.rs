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

#[test]
fn direct_abc_matches_the_reference_duet() {
    let source = include_str!("../../../benchmarks/score-readers/cases/duet.abc");
    let score = read_abc("duet.abc", source).unwrap();
    let mut expected = fixtures().remove(0);
    // The converter prefixes ABC voice IDs with P.
    for part in &mut expected.parts {
        part.id.remove(0);
    }
    assert_eq!(score, expected);
    assert_eq!(score.parts[0].notes[1].span.text(source), Some("D-"));
    assert_eq!(
        score.parts[0].words().unwrap()[1].syllables[0].notes,
        [1, 2]
    );
}

#[test]
fn direct_abc_exact_lengths_and_words() {
    let score = read_abc(
        "thirds",
        include_str!("../../../benchmarks/score-readers/cases/thirds.abc"),
    )
    .unwrap();
    assert_eq!(score.parts[0].notes[2].value.position.beat, q("2/3"));
    let source = "M:4/4\nL:1/4\nK:G\nF | =F F F F | F100000000/300000001\nw: Ca-li-for-nia _ _\nw: É-té * * | ô";
    let score = read_abc("song", source).unwrap();
    let part = &score.parts[0];
    assert!(part.clock.bars()[0].value.implicit);
    assert_eq!(part.notes[5].value.duration, q("100000000/300000001"));
    let words = part.words().unwrap();
    assert_eq!(words[0].text, "California");
    assert_eq!(words[0].syllables[3].notes, [3, 4, 5]);
    assert_eq!(words[1].text, "Été");
    assert_eq!(words[2].syllables[0].notes, [5]);
    assert_eq!(part.notes[1].value.pitch, part.notes[3].value.pitch);
    assert_ne!(part.notes[1].value.pitch, part.notes[5].value.pitch);
}

#[test]
fn direct_abc_bundled_parts() {
    fn collect(dir: &std::path::Path, paths: &mut Vec<std::path::PathBuf>) {
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                collect(&path, paths);
            } else if path.extension().is_some_and(|e| e == "abc") {
                paths.push(path);
            }
        }
    }
    let songs = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../songs");
    let mut paths = vec![];
    collect(&songs, &mut paths);
    assert_eq!(paths.len(), 23);
    let mut count = 0;
    for file in paths {
        let text = std::fs::read_to_string(&file).unwrap();
        let path = file
            .strip_prefix(&songs)
            .unwrap()
            .to_str()
            .unwrap()
            .replace('\\', "/");
        let path = path.as_str();
        let score = read_abc(path, &text).unwrap();
        let names: Vec<_> = text
            .lines()
            .filter_map(|l| {
                l.split_once("name=\"")
                    .map(|(_, n)| n.split('"').next().unwrap())
            })
            .collect();
        assert_eq!(
            score
                .parts
                .iter()
                .map(|p| p.name.as_str())
                .collect::<Vec<_>>(),
            names
        );
        for part in score.parts {
            count += 1;
            part.words().unwrap();
            for note in &part.notes {
                part.clock.time(note.value.position).unwrap();
            }
            if matches!(
                path,
                "wild-rover/score.abc" | "wild-rover/arrangements/choir.abc"
            ) {
                assert_eq!(part.notes[13].value.duration, q("3/8"));
                assert_eq!(part.notes[14].value.duration, q("5/8"));
            }
            if path == "danny-boy/score.abc" && part.id == "V" {
                assert_eq!(
                    part.marks
                        .iter()
                        .filter(|m| m.value.kind == "breath")
                        .count(),
                    14
                );
            }
        }
    }
    assert_eq!(count, 35);
}

#[test]
fn direct_abc_diagnostics() {
    for s in [
        "C/0",
        "C0",
        "C-D",
        "C-",
        "[CE",
        "[]",
        "!unknown!C",
        "!p",
        "C>G",
        "(C",
        "C)",
        "C\nw: a b",
        "C\nw: _",
        "C\nw: a-",
        "C\nw: a\n%%abc-include foo",
        "\"Cbad\"C",
        "\"D",
        "z-",
        "!p!",
        "[V:missing]C",
    ] {
        let err = read_abc("bad.abc", &format!("V:A name=\"One\"\nK:C\n{s}")).unwrap_err();
        assert!(err.contains("bad.abc:"), "{s}: {err}");
    }
}

#[test]
fn direct_abc_chords_and_marks() {
    for (symbol, expected) in [
        ("F6/9", &[0, 2, 5, 7, 9][..]),
        ("C7b9", &[0, 1, 4, 7, 10]),
        ("Cmaj7#11", &[0, 4, 6, 7, 11]),
        ("Csus2", &[0, 2, 7]),
        ("C7sus4", &[0, 5, 7, 10]),
        ("Cø7", &[0, 3, 6, 10]),
        ("CmMaj7", &[0, 3, 7, 11]),
        ("Caug", &[0, 4, 8]),
        ("Cno3/B♭", &[0, 7, 10]),
    ] {
        let score = read_abc("harmony", &format!("K:Am\n\"{symbol}\"[CEG]2- | [CEG]2")).unwrap();
        let p = &score.parts[0];
        assert_eq!(
            p.chords[0].value.pitch_classes,
            expected.iter().copied().collect(),
            "{symbol}"
        );
        assert_eq!(p.notes.len(), 6);
        assert_eq!(p.notes[5].value.tie, Some(Link::Stop));
        assert_eq!(p.notes[4].value.position, p.notes[3].value.position);
        assert_eq!(p.clock.bars()[0].value.duration, q("1"));
    }
    let score = read_abc(
        "drums",
        "V:D clef=perc\nK:C\nV:D\nI:percmap D D 38 normal\n!accent!D",
    )
    .unwrap();
    let p = &score.parts[0];
    assert_eq!(p.notes[0].value.pitch, Pitch::Unpitched);
    assert!(
        p.marks
            .iter()
            .any(|m| m.value.value == "percmap D D 38 normal")
    );
}

#[test]
fn direct_abc_rejects_bad_fields_and_unmatched_marks() {
    for s in [
        "",
        "M:3/4",
        "K:H",
        "Q:1/4=0\nK:G\nC",
        "M:1/4\nM:2/4\nK:C\nC",
        "V:A\nV:A\nK:C\nC",
        "V:A transpose=1\nK:G\nC",
        "X:1\nX:2\nK:C\nC",
        "L:1/4\nL:1/8\nK:C\nC",
        "K:D\nC\nw: -",
        "K:C\n!<(!C!>)!D",
        "K:C\n^C-|=C",
        "K:C\nC,,,,,,",
        "K:C\nb''''",
        "K:C\n\"C/Gbad\"G",
        "K:C\n\"C(9\"G",
        "K:C\nC\nw: a\\q",
        "K:C\nC-",
    ] {
        assert!(read_abc("bad", s).is_err(), "{s}");
    }
}

#[test]
fn direct_abc_printed_hyphen_is_distinct_from_syllable_break() {
    let source = "K:C\nC D E F |\nw: well\\-known ca - fé fin";
    let score = read_abc("print", source).unwrap();
    let p = &score.parts[0];
    let words = p.words().unwrap();
    assert_eq!(
        words.iter().map(|w| w.text.as_str()).collect::<Vec<_>>(),
        ["well-known", "café", "fin"]
    );
    assert_eq!(p.notes[2].value.lyrics[0].span.text(source), Some("fé"));
}

const DUET: &str = include_str!("../../../benchmarks/score-readers/cases/duet.musicxml");
const OFFSETS: &str = include_str!("../../../benchmarks/score-readers/cases/offsets.musicxml");
const MANIFEST: &str =
    "<container><rootfiles><rootfile full-path='nested/song.xml'/></rootfiles></container>";

fn archive(entries: &[(&str, &str)]) -> Vec<u8> {
    use std::io::Write;
    let mut output = Vec::new();
    let mut zip = rawzip::ZipArchiveWriter::new(&mut output);
    for &(name, data) in entries {
        let (mut file, config) = zip
            .new_file(name)
            .compression_method(rawzip::CompressionMethod::DEFLATE)
            .start()
            .unwrap();
        let mut writer = config.wrap(flate2::write::DeflateEncoder::new(
            &mut file,
            flate2::Compression::default(),
        ));
        writer.write_all(data.as_bytes()).unwrap();
        let (encoder, descriptor) = writer.finish().unwrap();
        encoder.finish().unwrap();
        file.finish(descriptor).unwrap();
    }
    zip.finish().unwrap();
    output
}

fn mxl(manifest: &str, xml: &str) -> Vec<u8> {
    archive(&[
        ("nested/song.xml", xml),
        ("META-INF/container.xml", manifest),
    ])
}

#[test]
fn musicxml_reference_models_and_mxl() {
    let [_, duet, offsets]: [Score; 3] = fixtures().try_into().unwrap();
    for (xml, expected) in [(DUET, duet), (OFFSETS, offsets)] {
        let score = read_score("song.musicxml", xml.as_bytes()).unwrap();
        assert_eq!(score, expected);
        let packed = read_score("song.mxl", &mxl(MANIFEST, xml)).unwrap();
        assert_eq!(packed, score);
        let span = &packed.parts[0].notes[0].span;
        assert_eq!(span.source, "song.mxl!/nested/song.xml");
        assert!(span.text(xml).unwrap().starts_with("<note>"));
    }
}

fn piece(measure: &str) -> String {
    format!(
        r#"<!DOCTYPE score-partwise SYSTEM "partwise.dtd"><score-partwise><part-list><score-part id="1"><part-name>Voice</part-name></score-part></part-list><part id="1"><measure number="1">{measure}</measure></part></score-partwise>"#
    )
}
const REST: &str = "<note><rest/><duration>1</duration></note>";

#[test]
fn musicxml_verses_assign_the_same_words_as_abc() {
    let abc = read_score(
        "words.abc",
        "L:1/4\nK:C\nC D E F G\nw: Ca-li-for-nia _\nw: É-té _ _ fin".as_bytes(),
    )
    .unwrap();
    let mut body = String::new();
    for ((step, one), two) in "CDEFG"
        .chars()
        .zip(["Ca", "li", "for", "nia", ""])
        .zip(["É", "té", "", "", "fin"])
    {
        body.push_str(&format!(
            "<note><pitch><step>{step}</step><octave>4</octave></pitch><duration>1</duration>"
        ));
        for (verse, text) in [(1, one), (2, two)] {
            let boundary = match text {
                "Ca" | "É" => "begin",
                "li" | "for" => "middle",
                "nia" | "té" => "end",
                _ => "single",
            };
            let extend = match (step, verse) {
                ('D', 2) | ('F', 1) => "<extend type='start'/>",
                ('C', _) | ('D', 1) | ('E', 1) | ('G', 2) => "",
                ('E', 2) => "<extend type='continue'/>",
                _ => "<extend type='stop'/>",
            };
            body.push_str(&format!("<lyric number='{verse}'><syllabic>{boundary}</syllabic><text>{text}</text>{extend}</lyric>"));
        }
        body.push_str("</note>");
    }
    let xml = piece(&body);
    let score = read_score("voice.xml", xml.as_bytes()).unwrap();
    assert_eq!(
        score.parts[0].words().unwrap(),
        abc.parts[0].words().unwrap()
    );
}

#[test]
fn musicxml_rejects_malformed_notation() {
    for bad in [
        "<backup><duration>1</duration></backup>",
        "<attributes><divisions>0</divisions></attributes>",
        "<note><chord/><rest/><duration>1</duration></note>",
        "<unknown/>",
        "<note><duration>1</duration></note>",
        "<note><rest/><duration>-1</duration></note>",
        "<direction><offset>-1</offset></direction>",
        "<note><pitch><step>H</step><octave>3</octave></pitch><duration>1</duration></note>",
        "<attributes><transpose/></attributes>",
        "<note><rest/><duration>1</duration><notations><ornaments/></notations></note>",
    ] {
        let e = read_score("bad.xml", piece(&format!("{bad}{REST}")).as_bytes()).unwrap_err();
        assert!(
            e.contains("bad.xml:") && e.contains("measure 1"),
            "{bad}: {e}"
        );
    }
    for s in [
        "<score-timewise/>",
        "<score-partwise>",
        "<!DOCTYPE score-partwise [<!ENTITY e 'text'>]><score-partwise/>",
        "<score-partwise/>",
    ] {
        assert!(read_score("bad.xml", s.as_bytes()).is_err());
    }
}

#[test]
fn musicxml_archive_limits_and_ambiguity() {
    for manifest in [
        "<container/>",
        "<container><rootfiles><rootfile full-path='../song.xml'/></rootfiles></container>",
        "<container><rootfiles><rootfile full-path='a.xml'/><rootfile full-path='nested/song.xml'/></rootfiles></container>",
        "<container><rootfiles><rootfile full-path='other.xml'/></rootfiles></container>",
    ] {
        assert!(read_score("bad.mxl", &mxl(manifest, DUET)).is_err());
    }
    assert!(
        read_score("bad.mxl", &mxl(&" ".repeat(65537), DUET))
            .unwrap_err()
            .contains("limit")
    );
    assert!(read_score("bad.mxl", b"PK\x03\x04").is_err());
    let names: Vec<_> = (0..129).map(|i| format!("f{i}")).collect();
    let entries: Vec<_> = names.iter().map(|n| (n.as_str(), "")).collect();
    assert!(
        read_score("many.mxl", &archive(&entries))
            .unwrap_err()
            .contains("limit")
    );
}

#[test]
fn musicxml_repeat_and_direction_boundaries() {
    let body = format!(
        "{REST}<direction><direction-type><dynamics><p/></dynamics></direction-type></direction><barline><repeat direction='backward' times='3'/></barline></measure><measure number='2'>{REST}"
    );
    let p = read_score("boundary.xml", piece(&body).as_bytes())
        .unwrap()
        .parts
        .remove(0);
    assert_eq!(p.marks[1].value.kind, "repeat");
    assert_eq!(p.marks[1].value.value, "backward 3");
    for m in &p.marks {
        assert_eq!(p.clock.anchor(m.value.position).unwrap(), "2:0");
    }
}

#[test]
fn musicxml_catalogue_and_breaths() {
    let body = r#"<attributes><time><beats>3+2</beats><beat-type>8</beat-type></time><key><fifths>1</fifths><mode>major</mode></key></attributes>
    <direction><direction-type><metronome><beat-unit>eighth</beat-unit><beat-unit-dot/><per-minute>120</per-minute></metronome></direction-type></direction>
    <direction><direction-type><wedge type="crescendo"/></direction-type></direction>
    <direction><direction-type><words>pizz.</words></direction-type></direction>
    <harmony><root><root-step>E</root-step><root-alter>-1</root-alter></root><kind text="7sus4">suspended-fourth</kind><degree print-object="no"><degree-value>7</degree-value><degree-alter>-1</degree-alter><degree-type>add</degree-type></degree><bass><bass-step>B</bass-step><bass-alter>-1</bass-alter></bass></harmony>
    <note print-object="no"><pitch><step>F</step><alter>0.5</alter><octave>4</octave></pitch><duration>1</duration><notations><articulations><breath-mark/></articulations><slur type="start"/><technical><up-bow/><harmonic><natural/></harmonic></technical><dynamics><other-dynamics>sf</other-dynamics></dynamics></notations></note>
    <direction><direction-type><wedge type="stop"/></direction-type></direction>
    <note><unpitched/><duration>1</duration></note>"#;
    let bytes = mxl(MANIFEST, &piece(body));
    let score = read_score("breath.mxl", &bytes).unwrap();
    let p = &score.parts[0];
    assert_eq!(p.marks[0].value.value, "3/8+2/8");
    assert_eq!(p.marks[2].value.value, "90");
    assert_eq!(p.marks[3].value.end.unwrap().beat, q("1"));
    assert_eq!(p.marks[5].value.kind, "breath-mark");
    assert_eq!(p.marks[5].value.pitch, Some(q("131/2")));
    assert_eq!(p.chords[0].value.symbol, "Eb7sus4/Bb");
    assert_eq!(p.chords[0].value.pitch_classes, [1, 3, 8, 10].into());
    assert!(p.notes[0].value.hidden);
    assert_eq!(p.notes[1].value.pitch, Pitch::Unpitched);
}

#[test]
fn musicxml_rejects_lossy_input() {
    for bad in [
        "<note><rest/><duration>1</duration><duration>2</duration></note>",
        "<note><rest/><duration>1</duration><lyric><text>sí</text></lyric></note>",
        "<note><rest/><duration>1</duration><tie type='start'/></note>",
        "<direction><direction-type><wedge type='stop'/></direction-type></direction>",
        "<sound tempo='nan'/>",
        "<direction><direction-type><octave-shift type='up'/></direction-type></direction>",
        "<barline><repeat direction='left'/></barline>",
        "<note><rest/><duration>1</duration><mystery/></note>",
        "<harmony><root><root-step>F</root-step></root><kind>unknown</kind></harmony>",
        "<note><rest/><duration>1</duration><notations><technical><bend/></technical></notations></note>",
    ] {
        assert!(
            read_score("bad.xml", piece(&format!("{bad}{REST}")).as_bytes()).is_err(),
            "{bad}"
        );
    }
}

#[test]
fn musicxml_bounded_archive_and_manifest() {
    let valid = MANIFEST.replace(
        "</rootfiles>",
        "<rootfile full-path='book.pdf' media-type='application/pdf'/></rootfiles>",
    );
    assert_eq!(
        read_score("ok.mxl", &mxl(&valid, DUET)).unwrap().title,
        "Two lines"
    );
    for bad in [
        archive(&[
            ("META-INF/container.xml", MANIFEST),
            ("nested/song.xml", DUET),
            ("nested/song.xml", OFFSETS),
        ]),
        archive(&[("nested/song.xml", DUET)]),
        mxl("<other/>", DUET),
        mxl(MANIFEST, "<broken>"),
        mxl(
            &MANIFEST.replace("nested/song.xml", &"x".repeat(1025)),
            DUET,
        ),
        mxl(MANIFEST, &" ".repeat(16 * 1024 * 1024 + 1)),
    ] {
        assert!(read_score("bad.mxl", &bad).is_err());
    }
    let mut corrupt = mxl(MANIFEST, DUET);
    corrupt[49] ^= 1;
    assert!(read_score("corrupt.mxl", &corrupt).is_err());
    assert!(read_score("large.xml", &vec![0; 16 * 1024 * 1024 + 1]).is_err());
}

#[test]
fn musicxml_invalid_pitch_lyrics_and_part_references() {
    for replacement in [
        "<step>X</step>",
        "<step>C</step><octave>12</octave>",
        "<step>C</step><alter>0.5</alter><octave>-2</octave>",
    ] {
        let xml = DUET.replace("<step>C</step><octave>4</octave>", replacement);
        assert!(read_score("bad.xml", xml.as_bytes()).is_err());
    }
    for (before, after) in [
        ("Go", "Go</text><text>on"),
        ("<text>Go</text>", "<syllabic>unknown</syllabic>"),
        ("<text>Go</text>", "<extend type='bad'/>"),
        ("<text>Go</text>", ""),
        ("id=\"B\"", "id=\"A\""),
        ("<part id=\"A\"", "<part id=\"X\""),
        ("<beat-type>4</beat-type>", ""),
        (
            "<time><beats>3</beats><beat-type>4</beat-type></time>",
            "<time/>",
        ),
        ("<step>C</step>", "<step>C</step><alter>99</alter>"),
    ] {
        assert!(
            read_score("bad.xml", DUET.replace(before, after).as_bytes()).is_err(),
            "{before}"
        );
    }
}

#[test]
fn musicxml_rejects_ambiguous_root_and_duplicate_voice() {
    for xml in [
        DUET.replace("<part-list>", "<part-list/><part-list>"),
        DUET.replace(
            "<duration>3</duration>",
            "<duration>3</duration><voice>1</voice><voice>2</voice>",
        ),
        DUET.replace("<part-list>", "<unknown/><part-list>"),
    ] {
        assert!(read_score("bad.xml", xml.as_bytes()).is_err());
    }
}
