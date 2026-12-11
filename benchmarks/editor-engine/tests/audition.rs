//! Exercise the same authored requests used by the offline worker on the native target.
use concert_editor_engine::{preview, production};
use serde_json::{Value, json};

fn parsed(text: &str) -> Value {
    serde_json::from_str(text).unwrap()
}

fn phrase(bar: usize) -> Value {
    json!({
        "abc": include_str!("../../../songs/row-home/score.abc"),
        "voice": "Voice",
        "lexicon": include_str!("../../../songs/row-home/lexicon.txt"),
        "accent": parsed(include_str!("../../../accents/irish-performance.json")),
        "compiled": include_bytes!("../../../singers/baritone/compiled.voice").as_slice(),
        "profile": parsed(include_str!("../../../singers/baritone/profile.json")),
        "start": [bar, 0], "end": if bar == 2 {json!([4,0])} else {Value::Null},
        "arc": [0.48,0.61,0.445,0.39], "transpose": 0, "syllable_count": 3
    })
}

fn edit() -> Value {
    json!({"syllables":[{"beat":0,"level":"mp"},{"beat":1.125,"level":"f"},{"beat":2,"level":"mp"}]})
}

#[test]
fn preview_applies_edits_and_rejects_damaged_calibration() {
    let render = |v| preview::render(serde_json::from_value(v).unwrap());
    let mut p = phrase(2);
    let written = render(p.clone()).unwrap();
    assert_eq!(written.len(), 134505);
    p["edit"] = edit();
    let edited = render(p.clone()).unwrap();
    assert_eq!(edited.len(), written.len());
    assert_ne!(edited, written);
    p["compiled"] = json!([]);
    assert!(render(p).is_err());
}

#[test]
fn full_mix_uses_the_performed_clock_and_both_stereo_channels() {
    let mut first = phrase(2);
    first["edit"] = edit();
    let request = json!({
        "phrases":[first,phrase(4)],
        "arrangement":include_str!("../../../songs/row-home/arrangement.abc"),
        "harp_part":"Harp",
        "instrument":parsed(include_str!("../../../instruments/lever-harp/model.json")),
        "performance":parsed(include_str!("../../../songs/row-home/performance.json"))
    });
    let [left, right] = production::render(serde_json::from_value(request).unwrap()).unwrap();
    assert_eq!((left.len(), right.len()), (441000, 441000));
    assert!(left.iter().chain(&right).all(|s| s.is_finite()));
    assert_ne!(left, right);
}
