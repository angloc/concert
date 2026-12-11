use concert_editor_engine::{
    PhraseSources,
    diction::{Accent, Lexicon},
    resolve,
};
use serde_json::json;

fn row() -> PhraseSources {
    serde_json::from_value(json!({
        "abc":include_str!("../../../songs/row-home/score.abc"),"voice":"V",
        "lexicon":include_str!("../../../songs/row-home/lexicon.txt"),
        "accent":serde_json::from_str::<serde_json::Value>(include_str!("../../../accents/irish-performance.json")).unwrap(),
        "start":[2,0],"end":[4,0]
    })).unwrap()
}

#[test]
fn row_home_uses_the_written_clock_and_compiled_voice_phone_inventory() {
    let source = row();
    let result = resolve(&source).unwrap();
    assert_eq!(result.len(), 3);
    let last = &result[2];
    assert_eq!(last.text, "home");
    assert_eq!(last.phones.onset, ["HH"]);
    assert_eq!(last.phones.nucleus, "OH");
    assert_eq!(last.phones.coda, ["M"]);
    assert_eq!(last.notes[0].start, 5.);
}

#[test]
fn joins_word_pieces_ties_and_melismas() {
    let mut src = row();
    src.abc = "L:1/4\nK:C\n[V:V] C- C D E\nw: call- _ _ ing".into();
    src.lexicon = "calling K THOUGHT1 L KIT0 NG".into();
    src.start = (1, 0.);
    src.end = None;
    let out = resolve(&src).unwrap();
    assert_eq!(out[0].notes.len(), 2);
    assert_eq!(out[0].notes[0].duration, 2.);
    assert_eq!(out[1].phones.onset, ["L"]);
    assert_eq!(out[1].phones.stress, 0);
    src.end = Some((1, 3.));
    assert!(resolve(&src).is_err());
    src.end = Some((1, 2.));
    assert!(resolve(&src).is_err());
}

#[test]
fn accent_rewrites_word_endings_and_links_r_inside_a_phrase() {
    let mut src = row();
    src.abc = "L:1/4\nK:C\n[V:V] C D E F\nw: far ark far, ark".into();
    src.lexicon = "far F START1 (r)\nark START1 K".into();
    src.accent = serde_json::from_value(
        json!({"vowels":{"START":["AA"]},"linking_r":true,"word_final_after_vowel":{"K":"X"}}),
    )
    .unwrap();
    src.start = (1, 0.);
    src.end = None;
    let out = resolve(&src).unwrap();
    assert_eq!(out[1].phones.onset, ["R"]);
    assert_eq!(out[1].phones.coda, ["X"]);
    assert!(out[3].phones.onset.is_empty());
}

#[test]
fn pronunciation_checks_lexical_symbols_and_finds_the_longest_legal_onset() {
    let accent:Accent=serde_json::from_value(json!({"vowels":{"KIT":["IH"],"BAD":["IH","IH"],"NONE":[],"UNKNOWN":["?"]},"rhotic":true,"consonants":{"T":["T_DENTAL"]}})).unwrap();
    assert!(Lexicon::parse("a KIT1\na KIT0").is_err());
    for invalid in ["KIT", "KIT4", "?", "BAD1", "NONE1", "UNKNOWN1", "K"] {
        let text = format!("a {invalid}");
        assert!(
            Lexicon::parse(&text)
                .unwrap()
                .pronounce("a", &accent)
                .is_err()
        );
    }
    let lex = Lexicon::parse("a KIT1 NG T R KIT2 (r) # annotation").unwrap();
    let (out, _) = lex.pronounce("A", &accent).unwrap();
    assert_eq!(out[0].coda, ["NG"]);
    assert_eq!(out[1].onset, ["T_DENTAL", "R"]);
    assert_eq!(out[1].coda, ["R"]);
    assert!(lex.pronounce("missing", &accent).is_err());
}
