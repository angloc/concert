use concert_engine::{
    score::read_abc,
    structure::{lead, voice},
};
use serde_json::{Value, json};

#[test]
fn sparse_starts_merge_without_splitting_words() {
    let score=read_abc("test.abc","X:1\nT:Test\nM:4/4\nL:1/4\nQ:1/4=120\nV:V name=\"Voice\"\nK:C\n[V:V]\nz C D E | !breath!F G A z |]\nw: Hel- lo! now we go home\n").unwrap();
    let p = &score.parts[0];
    let auto = voice(&p.clock, p, &Value::Null).unwrap();
    assert_eq!(
        auto,
        voice(&p.clock, p, &json!({"format_version":1})).unwrap()
    );
    assert_eq!(auto["gaps"], json!([["0", "1"], ["7", "8"]]));
    assert_eq!(
        auto["phrases"],
        json!([{"start":"1:1","quarter":"1"},{"start":"1:3","quarter":"3"},{"start":"2:1","quarter":"5"}])
    );
    let sparse = voice(&p.clock, p, &json!({"phrases":[{"start":"2:0","verse":3}]})).unwrap();
    assert_eq!(sparse["phrases"][2]["verse"], 3);
    let mut changed = score.clone();
    let part = &mut changed.parts[0];
    let mut tempo = part
        .marks
        .iter()
        .find(|m| m.value.kind == "tempo")
        .unwrap()
        .clone();
    tempo.value.position = part.clock.position("2:0").unwrap();
    tempo.value.value = "60".into();
    part.marks.push(tempo);
    let plan = lead(
        &changed,
        &changed.parts[0],
        &json!({"instrumental_sections":[{"name":"end","duration_quarters":"1/2"}]}),
    )
    .unwrap();
    assert_eq!(plan["seconds"], 6.);
    assert_eq!(plan["sections"]["end"], "15/2");
}

#[test]
fn held_notes_are_not_gaps() {
    let score=read_abc("held.abc","X:1\nT:Test\nM:4/4\nL:1/4\nQ:1/4=120\nV:V name=\"Voice\"\nK:C\n[V:V]\nC D z E |]\nw: Hold _ on\n").unwrap();
    let p = &score.parts[0];
    let v = voice(&p.clock, p, &Value::Null).unwrap();
    assert_eq!(v["gaps"], json!([["2", "3"]]));
    assert_eq!(v["phrases"][1]["start"], "1:3");
}

#[test]
fn continuous_singing_recovers_metric_phrases_without_cutting_words() {
    let short = read_abc("cross.abc","X:1\nT:Test\nM:4/4\nL:1/4\nQ:1/4=120\nV:V name=\"Voice\"\nK:C\n[V:V]\nC4 | D3 E | F G3 | A4 | B4 |]\nw: Sing a lit- tle more for me\n").unwrap();
    let p = &short.parts[0];
    let auto = voice(&p.clock, p, &Value::Null).unwrap();
    assert_eq!(
        auto["phrases"],
        json!([{"start":"1:0","quarter":"0"},{"start":"4:0","quarter":"12"}])
    );
    let explicit = json!({"phrases":[{"start":"1:0","verse":1,"mood":"plain"}]});
    assert_eq!(
        voice(&p.clock, p, &explicit).unwrap()["phrases"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
}

#[test]
fn metric_break_keeps_the_pickup_with_the_following_line() {
    let score = read_abc(
        "pickup.abc",
        concat!(
            "X:1\nT:Pickup\nM:3/4\nL:1/8\nQ:1/4=126\nV:V name=\"Voice\"\nK:C\n[V:V]\n",
            "z5 C | D6 | E6 | F4 G2 | A4 B2 | c6 | d6 | e6 | f4 z2 |]\n",
            "w: I sang a song of love and sailed a-way home\n",
        ),
    )
    .unwrap();
    let part = &score.parts[0];
    let plan = voice(&part.clock, part, &Value::Null).unwrap();
    let phrases = plan["phrases"].as_array().unwrap();
    assert_eq!(phrases.len(), 2);
    assert_eq!(phrases[0]["start"], "1:5/2");
    assert_eq!(phrases[1]["start"], "5:2");
}
