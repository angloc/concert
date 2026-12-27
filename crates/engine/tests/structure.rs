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
fn expression_precedence_and_reset() {
    use concert_engine::expression::resolve;
    let score = read_abc("row.abc", include_str!("../../../songs/row-home/score.abc")).unwrap();
    let part = &score.parts[0];
    let apply = |perf: &Value| {
        let structure = voice(&part.clock, part, perf).unwrap();
        resolve(part, perf, structure["phrases"].as_array().unwrap())
    };
    let defaults = apply(&Value::Null).unwrap();
    assert_eq!(defaults[0].arc[0], 0.48);
    assert_eq!(defaults[1].arc[0], 0.41);
    assert_eq!(defaults[0].syllables[2].stretch, 1.055);
    let mut perf = json!({"format_version":1,"rules":{"weights":{"phrase_arch":0,"high_loud":0.4}},
    "colour":{"soft":[0.1,0.8],"bright":[0.8,0.1]},
    "mood_presets":{"quiet":{"colour":"soft","weights":{"high_loud":0}}},
    "phrases":[{"start":"4:0","mood":"quiet","colour":"bright","arc":{"peak":0.78},"tempo":{"final_stretch":1},
    "quiet_vibrato":{"extent_semitones":0.2,"onset_seconds":0.3},
    "syllables":{"4:2":{"late_seconds":0,"vibrato":{"extent_semitones":0,"onset_seconds":0}}}}]});
    let lines = apply(&perf).unwrap();
    assert_eq!(lines[0].arc[1], 0.48);
    assert_eq!(lines[0].high_loud, 0.4);
    assert_eq!(lines[1].high_loud, 0.);
    assert_eq!(lines[1].colour, [0.8, 0.1]);
    assert_eq!(lines[1].arc[1], 0.78);
    assert_eq!(lines[1].syllables[0].vibrato, Some([0.2, 0.3]));
    let last = &lines[1].syllables[2];
    assert_eq!(last.vibrato, Some([0., 0.]));
    assert_eq!(last.late_seconds, Some(0.));
    assert_eq!(last.stretch, 1.);
    perf["phrases"][0].as_object_mut().unwrap().remove("colour");
    assert_eq!(apply(&perf).unwrap()[1].colour, [0.1, 0.8]);
    perf["phrases"][0]["colour"] = json!("unknown");
    assert!(apply(&perf).is_err());
    perf["phrases"][0]["colour"] = json!("soft");
    perf["phrases"][0]["tempo"]["final_stretch"] = json!(0);
    assert!(apply(&perf).is_err());
    assert_eq!(apply(&json!({"format_version":1})).unwrap(), defaults);
}

#[test]
fn charge_follows_the_key_and_written_chords() {
    let score=read_abc("key.abc","X:1\nT:Test\nM:4/4\nL:1/4\nQ:1/4=120\nV:V name=\"Voice\"\nK:G\n[V:V]\nG \"D\"D E G |]\nw: Go on and sing\n").unwrap();
    let part = &score.parts[0];
    let structure = voice(&part.clock, part, &Value::Null).unwrap();
    let lines = concert_engine::expression::resolve(
        part,
        &Value::Null,
        structure["phrases"].as_array().unwrap(),
    )
    .unwrap();
    assert_eq!(lines[0].syllables[0].charge, 0.);
    assert_eq!(lines[0].syllables[1].charge, 0.);
    assert_eq!(lines[0].syllables[2].charge, 0.24);
}

#[test]
fn sung_lines_supply_phrasing_in_continuous_music() {
    let score = read_abc(
        "continuous.abc",
        include_str!("../../../songs/leaving-of-liverpool/score.abc"),
    )
    .unwrap();
    let part = &score.parts[0];
    let plan = voice(&part.clock, part, &Value::Null).unwrap();
    let starts = plan["phrases"].as_array().unwrap();
    assert_eq!(starts.len(), 32);
    assert_eq!(starts[2]["start"], "7:0");
    assert_eq!(starts[8]["start"], "19:0");
}

#[test]
fn layout_does_not_override_written_breaths() {
    let score = read_abc(
        "breaths.abc",
        include_str!("../../../songs/danny-boy/score.abc"),
    )
    .unwrap();
    let part = &score.parts[0];
    let plan = voice(&part.clock, part, &Value::Null).unwrap();
    assert_eq!(plan["phrases"].as_array().unwrap().len(), 16);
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

#[test]
fn tempo_changes_inside_a_held_note_and_cues_use_the_same_clock() {
    use concert_engine::{expression::resolve, performance::Timeline};
    let score = read_abc(
        "held.abc",
        "X:1\nT:Test\nM:4/4\nL:1/4\nQ:1/4=120\nV:V name=\"Voice\"\nK:C\n[V:V]\nC4 |]\nw: Hold\n",
    )
    .unwrap();
    let part = &score.parts[0];
    let perf = json!({"phrases":[{"start":"1:0","tempo":{"final_stretch":2}}]});
    let mut written = lead(&score, part, &perf).unwrap();
    written["tempo"]
        .as_array_mut()
        .unwrap()
        .push(json!({"quarter":"2","bpm":60}));
    written["cues"] = json!({"beat":{"at":"1:3"},"fixed":{"elapsed_seconds":0.75},"end":{"word":"hold","edge":"end"}});
    let lines = resolve(part, &perf, perf["phrases"].as_array().unwrap()).unwrap();
    let time = Timeline::new(&written, &lines, &perf).unwrap();
    let report = time
        .report(
            part,
            &written,
            &[json!({"word":"hold","occurrence":1,"end":6.,"acoustic_end":5.95})],
        )
        .unwrap();
    assert_eq!(
        report,
        json!({"seconds":6.,"cues":{"beat":4.,"fixed":0.75,"end":6.},"acoustic_cues":{"beat":4.,"fixed":0.75,"end":5.95}})
    );
}
