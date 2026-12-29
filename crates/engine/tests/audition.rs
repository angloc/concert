//! Exercise the same authored requests used by the offline worker on the native target.
use concert_engine::{preview, production};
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

fn row_home() -> Value {
    let mut p = phrase(2);
    p["production"] = json!({"lead":"Voice","anchor":"2:0","performance":parsed(include_str!("../../../songs/row-home/performance.json"))});
    p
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
    let mut request = json!({
        "phrases":[first,phrase(4)],
        "arrangement":include_str!("../../../songs/row-home/arrangement.abc"),
        "harp_part":"Harp",
        "instrument":parsed(include_str!("../../../instruments/lever-harp/model.json")),
        "performance":parsed(include_str!("../../../songs/row-home/performance.json"))
    });
    // Stretch only the interlude. The harp keeps ringing across the mix
    // boundary and a step just before it continues into the final second.
    request["performance"]["instrumental_sections"][1]["performed_quarters"] = json!("27/2");
    request["performance"]["footfalls"] =
        json!([{"at_quarters":"27/2","offset_seconds":-0.09,"weight":0.8}]);
    let [left, right] = production::render(serde_json::from_value(request).unwrap()).unwrap();
    assert_eq!((left.len(), right.len()), (17 * 44100, 17 * 44100));
    // Continuous reference at the join, in the early reflections and
    // in the decay. Allow one PCM16 step for floating-point differences.
    for (i, l, r) in [
        (705_535, 0.00862626, 0.00139196),
        (705_536, 0.00850697, 0.00112519),
        (705_537, 0.00843335, 0.00087782),
        (708_500, -0.03498948, -0.03475710),
        (722_800, 0.04001557, 0.01619152),
    ] {
        assert!(
            (left[i] - l).abs().max((right[i] - r).abs()) < 1. / 32768.,
            "frame {i}"
        );
    }
    assert!(left.iter().chain(&right).all(|s| s.is_finite()));
    assert_ne!(left, right);
}

#[test]
fn editing_one_phrase_reuses_only_unaffected_plans() {
    let mut input = json!({
        "phrases":[phrase(2),phrase(4)],
        "arrangement":include_str!("../../../songs/row-home/arrangement.abc"),
        "harp_part":"Harp",
        "instrument":parsed(include_str!("../../../instruments/lever-harp/model.json")),
        "performance":parsed(include_str!("../../../songs/row-home/performance.json"))
    });
    let mut session = production::Session::default();
    let plan = |session: &mut production::Session, value: &Value| {
        session
            .plan(serde_json::from_value(value.clone()).unwrap())
            .unwrap()
    };
    let original = plan(&mut session, &input);
    assert_eq!(original.reused, 0);
    let mut remapped = input.clone();
    for mapping in [
        json!({"source":["2:0"],"reading":"ro-w","division":[1,2]}),
        json!({"source":["2:0","2:1"],"reading":"row"}),
        json!({"source":["2:0","2:1"],"division":[1,3]}),
    ] {
        remapped["phrases"][0]["articulation"] =
            json!({"syllables":[{},{},{}],"mappings":[mapping]});
        let mapped = plan(&mut session, &remapped);
        assert_eq!(mapped.reused, 1);
        assert_eq!(mapped.events[1], original.events[1]);
    }
    assert_eq!(plan(&mut session, &input).reused, 1);
    let mut paired = input.clone();
    paired["phrases"][0]["articulation"] = json!({"syllables":[{"delivery":{"vowel_pair":{"from":"FLEECE","to":"PALM","turn":0.5}}},{},{}]});
    let changed = plan(&mut production::Session::default(), &paired);
    assert_eq!(
        changed.events[0]
            .iter()
            .filter(|g| g.syl == 0 && g.role == "nuc")
            .count(),
        2
    );
    assert_eq!(changed.events[1], original.events[1]);
    paired["phrases"][0]["articulation"]["phrase"] = json!({"tempo_percent":80,"gain_db":-2});
    paired["phrases"][0]["articulation"]["syllables"][0]["delivery"]["vowel_pair"]["width"] =
        json!(0.2);
    let slower = plan(&mut production::Session::default(), &paired);
    assert!(slower.events[1][0].t0 > original.events[1][0].t0);
    let mut whole = input.clone();
    whole["performance"] = json!({"format_version":1});
    whole["phrases"] = json!([phrase(2)]);
    whole["phrases"][0]["end"] = Value::Null;
    whole["phrases"][0]["syllable_count"] = json!(6);
    whole["phrases"][0]["articulation"] = json!({"syllables":[{},{},{},{},{},{}]});
    assert_eq!(
        plan(&mut production::Session::default(), &whole)
            .events
            .len(),
        2
    );
    assert_eq!(plan(&mut session, &input).reused, 2);
    input["phrases"][0]["edit"] = edit();
    let edited = plan(&mut session, &input);
    assert_eq!(edited.reused, 1);
    assert_ne!(edited.events[0], original.events[0]);
    assert_eq!(edited.events[1], original.events[1]);
    assert_eq!(
        edited.events,
        plan(&mut production::Session::default(), &input).events
    );
    input["phrases"][1]["compiled"] = json!([]);
    assert!(
        session
            .plan(serde_json::from_value(input).unwrap())
            .is_err()
    );
}

#[test]
fn lyric_division_does_not_turn_part_of_a_word_into_a_weak_form() {
    let mut p = phrase(7);
    p["lexicon"] = json!(include_str!(
        "../../../songs/leaving-of-liverpool/lexicon.txt"
    ));
    p["syllable_count"] = json!(9);
    let score = include_str!("../../../songs/leaving-of-liverpool/score.abc");
    let mut sing = |abc: &str| {
        p["abc"] = json!(abc);
        preview::render(serde_json::from_value(p.clone()).unwrap()).unwrap()
    };
    let original = sing(score);
    let respaced = sing(&score.replace("Cal-i-for-nia", "Cal-i-fo-rnia"));
    assert!(
        original == respaced,
        "same word and notes sounded different"
    );
}

#[test]
fn diphthong_turn_and_emphasis_change_the_sound_on_the_same_clock() {
    let mut p = phrase(2);
    p["lexicon"] = json!("row R PRICE1\nhome HH GOAT1 M");
    let mut sing = |choice: Value| {
        p["articulation"] = json!({"syllables":[choice,{},{}]});
        preview::render(serde_json::from_value(p.clone()).unwrap()).unwrap()
    };
    let early = sing(json!({"transition":"earlier"}));
    let late = sing(json!({"transition":"later"}));
    let quiet = sing(json!({"transition":"later","emphasis":"subdued"}));
    let first = sing(json!({"delivery":{"movement":[0.1,0.4]}}));
    let last = sing(json!({"delivery":{"movement":[0.6,0.9]}}));
    assert_eq!(first.len(), last.len());
    assert!(first.iter().zip(&last).any(|(a, b)| (a - b).abs() > 0.001));
    assert_eq!(early.len(), late.len());
    assert_eq!(quiet.len(), late.len());
    assert!(early != late && quiet != late);
}

#[test]
fn release_a_word_final_d_before_f_but_preserve_the_transition_to_v() {
    let sing = |second: &str, phone: &str, join: &str| {
        let mut p = phrase(2);
        p["voice"] = json!("V");
        p["abc"] = json!(format!(
            "Q:1/4=90\nL:1/4\nK:C\n[V:V] z3 | C D E |\nw: bound{join}{second} home"
        ));
        p["lexicon"] = json!(format!(
            "bound B MOUTH1 N D\n{second} {phone} KIT1 T\nbound{second} B MOUTH1 N D {phone} KIT1 T\nhome HH GOAT1 M"
        ));
        preview::render(serde_json::from_value(p).unwrap()).unwrap()
    };
    let separate = sing("fit", "F", " ");
    let joined = sing("fit", "F", "-");
    assert_eq!(separate.len(), joined.len());
    assert!(separate != joined);
    assert!(sing("vit", "V", " ") == sing("vit", "V", "-"));
}

#[test]
fn inspect_uses_the_edited_clock_without_a_compiled_singer() {
    let inspect = |value| preview::inspect(serde_json::from_value(value).unwrap());
    let mut input = phrase(2);
    input["compiled"] = json!([]);
    let original = inspect(input.clone()).unwrap();
    assert_eq!(original.len(), 3);
    assert_eq!(original[0]["notes"], 1);
    assert!(original[0]["articulation"].is_null());
    input["edit"] = edit();
    input["articulation"] = json!({"syllables":[{"emphasis":"subdued"},{},{}]});
    let edited = inspect(input.clone()).unwrap();
    assert_eq!(edited[0]["articulation"]["emphasis"], "subdued");
    assert_ne!(original[0]["vowel_ms"], edited[0]["vowel_ms"]);
    input["syllable_count"] = json!(7);
    assert!(inspect(input).is_err());
}

#[test]
fn automatic_performance_and_sparse_overrides() {
    let mut input = json!({
        "phrases":[phrase(2),phrase(4)],
        "arrangement":include_str!("../../../songs/row-home/arrangement.abc"),
        "harp_part":"Harp",
        "instrument":parsed(include_str!("../../../instruments/lever-harp/model.json"))
    });
    let plan = |input: &Value| {
        production::Session::default()
            .plan(serde_json::from_value(input.clone()).unwrap())
            .unwrap()
    };
    for line in input["phrases"].as_array_mut().unwrap() {
        line.as_object_mut().unwrap().remove("arc");
    }
    let automatic = plan(&input);
    for (group, field) in [("body", "modes"), ("register", "decay_seconds")] {
        let mut bad = input.clone();
        bad["instrument"][group][field] = json!([]);
        let error = production::Session::default()
            .plan(serde_json::from_value(bad).unwrap())
            .err()
            .expect("empty profile table accepted");
        assert!(error.contains(field), "{error}");
    }
    let mut stray = input.clone();
    stray["performance"] =
        json!({"format_version":1,"players":{"Harp":{"overrides":{"1:0:49":{"velocity":0.4}}}}});
    assert!(
        production::Session::default()
            .plan(serde_json::from_value(stray).unwrap())
            .err()
            .unwrap()
            .contains("1:0:49")
    );
    // Older saved harp requests predate explicit excitation settings.
    for key in ["pluck", "register", "body"] {
        input["instrument"].as_object_mut().unwrap().remove(key);
    }
    input["performance"] = json!({"format_version":1});
    assert_eq!(automatic.events, plan(&input).events);
    input["performance"] = json!({"format_version":1,"rules":{"weights":{"phrase_arch":1.0,"final_ritard":0.055,"punctuation":0.012,"duration_contrast":0.008,"high_loud":0.18,"melodic_charge":0.12}}});
    assert_eq!(automatic.events, plan(&input).events);
    input["performance"]["phrases"] =
        json!([{"start":"4:0","tempo":{"final_stretch":1},"syllables":{"4:1":{"late_seconds":0}}}]);
    let changed = plan(&input);
    assert_eq!(automatic.events[0], changed.events[0]);
    assert_ne!(automatic.events[1], changed.events[1]);
    input["phrases"][0]["variation"] = json!({"seed":77,"pitch_cents":8,"timing_ms":6});
    let varied = plan(&input);
    assert_eq!(varied.events, plan(&input).events);
    assert_ne!(varied.events[0], changed.events[0]);
    assert_eq!(varied.events[1], changed.events[1]);
    input["phrases"][0]["variation"]["seed"] = json!(78);
    assert_ne!(varied.events[0], plan(&input).events[0]);
    for invalid in [json!({"pitch_cents":1201}), json!({"timing_ms":-1})] {
        input["phrases"][0]["variation"] = invalid;
        assert!(serde_json::from_value::<production::Production>(input.clone()).is_err());
    }
    assert!(
        changed.events[1]
            .iter()
            .any(|s| s.syl == 1 && s.role == "nuc" && (s.t0 - 6.7033).abs() < 0.0001)
    );
}

#[test]
fn invalid_seat_and_bowed_profile_are_rejected_before_render() {
    let mut input = json!({
        "phrases":[phrase(2),phrase(4)],
        "arrangement":include_str!("../../../songs/row-home/arrangement.abc"),
        "harp_part":"Harp",
        "instrument":parsed(include_str!("../../../instruments/lever-harp/model.json")),
        "mix":{"stage_degrees":{"voice":100}}
    });
    let reject = |data: &Value, field: &str| {
        let error = production::Session::default()
            .plan(serde_json::from_value(data.clone()).unwrap())
            .err()
            .expect("invalid player accepted");
        assert!(error.contains(field), "{error}");
    };
    reject(&input, "stage angle");
    input["mix"] = json!({});
    for hit in [
        json!({"at_quarters":"1/0","weight":1}),
        json!({"at_quarters":0}),
    ] {
        input["performance"] = json!({"format_version":1,"footfalls":[hit]});
        reject(&input, "footfalls");
    }
    input["instrument"] = parsed(include_str!("../../../instruments/reed-pipes/model.json"));
    let original = input["arrangement"].take();
    input["arrangement"] = json!("X:1\nM:3/4\nL:1/4\nV:H name=\"Harp\"\nK:C\n[V:H] [CEG]3 |]\n");
    for controls in [
        json!({"shape_quarters":[[1,1],[0.5,0]]}),
        json!({"shape_quarters":[[1,-0.1]]}),
    ] {
        input["performance"] = json!({"format_version":1,"players":{"Harp":{"overrides":{"1:0:60":{"controls":controls}}}}});
        reject(&input, "shape_quarters");
    }
    input["performance"] = json!({"format_version":1});
    input["instrument"]["voices"][0][0] = json!(3);
    reject(&input, "voices[0]");
    input["arrangement"] = original;
    input["instrument"] = parsed(include_str!("../../../instruments/low-whistle/model.json"));
    reject(&input, "one whistle line");
    let harp = input["arrangement"].take();
    input["arrangement"] = json!("X:1\nM:3/4\nL:1/4\nV:H name=\"Harp\"\nK:C\n[V:H] D E z |]\n");
    for (controls, field) in [
        (json!({"b":[0.4,-0.2,0.5]}), "breath"),
        (json!({"st":0.0}), "whistle st"),
        (json!({"rel":-0.1}), "rel"),
    ] {
        input["performance"] = json!({"format_version":1,"players":{"Harp":{"overrides":{"1:0:62":{"controls":controls}}}}});
        reject(&input, field);
    }
    input["performance"] = json!({"format_version":1});
    input["instrument"]["tuning_cents"] = json!(12000);
    reject(&input, "tuning_cents");
    input["arrangement"] = harp;
    input["instrument"] = parsed(include_str!("../../../instruments/bodhran/model.json"));
    reject(&input, "unpitched");
    let arrangement = input["arrangement"].take();
    input["arrangement"] =
        json!("X:1\nM:3/4\nL:1/4\nV:H name=\"Harp\" clef=perc\nK:C\n[V:H] C .C z |]\n");
    input["instrument"]["resonance_hz"] = json!(0);
    reject(&input, "resonance_hz");
    input["arrangement"] = arrangement;
    input["instrument"] = parsed(include_str!("../../../instruments/double-bass/model.json"));
    reject(&input, "one arco line");
    input["arrangement"] = json!(include_str!(
        "../../../songs/bowed-string-audition/double-bass-range.abc"
    ));
    input["harp_part"] = json!("Bowed string");
    for (phrases, field) in [
        (json!({"2:0":{"players":0}}), "players"),
        (json!({"1:0":{"players":2}}), "1:0"),
        (json!({"2:0":{"gain":-1}}), "gain"),
    ] {
        input["performance"] =
            json!({"format_version":1,"players":{"Bowed string":{"phrases":phrases}}});
        reject(&input, field);
    }
    input["performance"] = json!({"format_version":1});
    input["instrument"]["body_scale"] = json!(0.);
    reject(&input, "body_scale");
    input["instrument"]["body_scale"] = json!(0.62);
    input["instrument"]["bow"]["register_voicing"]["width_hz"] = json!(0.);
    reject(&input, "register_voicing");
}

#[test]
fn shared_clock_accounts_for_a_stretched_interlude() {
    let mut input = json!({
        "phrases":[phrase(2),phrase(4)],
        "arrangement":include_str!("../../../songs/row-home/arrangement.abc"),
        "harp_part":"Harp",
        "instrument":parsed(include_str!("../../../instruments/lever-harp/model.json")),
        "performance":parsed(include_str!("../../../songs/row-home/performance.json"))
    });
    let plan = |v: Value| {
        production::Session::default()
            .plan(serde_json::from_value(v).unwrap())
            .unwrap()
    };
    let normal = plan(input.clone());
    // The arrangement inserts a fourth quarter into the three-quarter vocal rest.
    input["performance"]["instrumental_sections"][1]["duration_quarters"] = json!(4);
    input["performance"]["instrumental_sections"][1]["performed_quarters"] = json!(21);
    input["arrangement"] = json!(
        "X:1\nM:3/4\nL:1/4\nV:P name=\"Pipes\"\nV:W name=\"Whistle\"\nK:C\n[V:P] [C,CG]3- | [C,CG]3- | [C,CG]3- | [C,CG]3- | [C,CG]3 |]\n[V:W] D3- | D3- | D3- | D3- | D3 |]"
    );
    input["harp_part"] = json!("Pipes");
    input["instrument"] = parsed(include_str!("../../../instruments/reed-pipes/model.json"));
    input["additional_players"] = json!([{"instrument_part":"Whistle","instrument":parsed(include_str!("../../../instruments/low-whistle/model.json"))}]);
    let longer = plan(input);
    assert_eq!(normal.events[0], longer.events[0]);
    assert!((longer.events[1][0].t0 - normal.events[1][0].t0 - 12.).abs() < 1e-8);
}

#[test]
fn performed_editor_readings_follow_the_native_clock() {
    let mut p = phrase(7);
    p["abc"] = json!(include_str!(
        "../../../songs/leaving-of-liverpool/score.abc"
    ));
    p["lexicon"] = json!(include_str!(
        "../../../songs/leaving-of-liverpool/lexicon.txt"
    ));
    p["accent"] = parsed(include_str!("../../../accents/scouse.json"));
    p["syllable_count"] = json!(9);
    p["production"] = json!({"lead":"Voice","anchor":"7:0","performance":parsed(include_str!("../../../songs/leaving-of-liverpool/performance.json"))});
    let inspect = |p: &Value| preview::inspect(serde_json::from_value(p.clone()).unwrap());
    let inherited = inspect(&p).unwrap();
    assert_eq!(inherited[1]["sung_as"], "i'm");
    assert_eq!(inherited[1], inherited[2]);
    assert_eq!(inherited[3]["vowel_ms"], 543);
    assert_eq!(inherited[8]["vowels"], json!([262, 347]));
    let mut edits = vec![json!({}); 9];
    let end = inherited[3]["finish"].as_f64().unwrap();
    let trim = end - inherited[3]["written_end"].as_f64().unwrap() - 0.1;
    edits[3] = json!({"delivery":{"release_seconds":trim}});
    p["articulation"] = json!({"syllables":edits});
    let shorter = inspect(&p).unwrap();
    assert_eq!(shorter[3]["vowel_ms"], 443);
    assert!((end - shorter[3]["finish"].as_f64().unwrap() - 0.1).abs() < 1e-6);
    assert_eq!(shorter[4], inherited[4]);
    let pcm = preview::render(serde_json::from_value(p.clone()).unwrap()).unwrap();
    let middle = 0.55 + end - inherited[0]["begin"].as_f64().unwrap() - 0.05;
    let pos = (middle * 44100.) as usize;
    let rms = (pcm[pos - 441..pos + 441].iter().map(|v| v * v).sum::<f64>() / 882.).sqrt();
    assert!(rms < 0.0005, "gap still sounds at RMS {rms}");
    for bad in [trim - 0.43, trim + 0.3] {
        p["articulation"]["syllables"][3]["delivery"]["release_seconds"] = json!(bad);
        assert!(inspect(&p).is_err());
    }
    p["articulation"]["phrase"] = json!({"tempo_percent":20});
    assert!(inspect(&p).unwrap_err().contains("Phrase timing"));
    edits[1] = json!({"delivery":{"join_next_as":""}});
    edits[3] = json!({"delivery":{"late_seconds":0,"gain_db":0}});
    edits[8] = json!({"delivery":{"vowel_pair":{"from":"FLEECE","to":"PALM","turn":0.60}}});
    p["articulation"] = json!({"syllables":edits});
    let revised = inspect(&p).unwrap();
    assert_eq!(revised[1]["notes"], 1);
    assert!(revised[3]["vowel_ms"].as_u64().unwrap() < 200);
    assert_eq!(revised[8]["vowels"], json!([365, 243]));
    p["articulation"]["syllables"][8]["delivery"] = json!({"single_vowel":true});
    assert_eq!(
        inspect(&p).unwrap()[8]["vowels"].as_array().unwrap().len(),
        1
    );
    for bad in [
        json!({"gain_db":13}),
        json!({"late_seconds":1}),
        json!({"vowel_pair":{"from":"TRAP","to":"PALM","turn":1.2}}),
    ] {
        p["articulation"]["syllables"][8]["delivery"] = bad;
        assert!(inspect(&p).is_err());
    }
}

#[test]
fn split_uses_one_written_note_and_keeps_the_next_occurrence() {
    let mut p = row_home();
    p["abc"] = json!(
        p["abc"]
            .as_str()
            .unwrap()
            .replace("Row row home", "Fire row home")
    );
    p["lexicon"] = json!("fire F PRICE1 R\nrow R GOAT1\nhome HH GOAT1 M");
    let inspect = |p: &Value| preview::inspect(serde_json::from_value(p.clone()).unwrap());
    let original = inspect(&p).unwrap();
    assert_eq!(original[0]["source"], "2:0");
    let split = json!({"source":["2:0"], "reading":"fi-er","division":[2,5]});
    p["articulation"] = json!({"syllables":[{},{},{}],"mappings":[split]});
    let changed = inspect(&p).unwrap();
    let units = changed[0]["units"].as_array().unwrap();
    assert_eq!(units.len(), 2);
    assert_eq!(units[0]["notes"][0]["midi"], units[1]["notes"][0]["midi"]);
    assert_eq!(units[0]["notes"][0]["end"], units[1]["notes"][0]["start"]);
    assert_eq!(changed[1]["source"], original[1]["source"]);
    assert_ne!(
        preview::render(serde_json::from_value(p.clone()).unwrap()).unwrap(),
        {
            let mut base = p.clone();
            base["articulation"] = Value::Null;
            preview::render(serde_json::from_value(base).unwrap()).unwrap()
        }
    );
    for bad in [json!([0, 1]), json!([1, 100]), json!([1, 0])] {
        p["articulation"]["mappings"][0]["division"] = bad;
        assert!(inspect(&p).is_err());
    }
}

#[test]
fn assignment_checks_anchors_and_keeps_pitches() {
    let mut p = row_home();
    let inspect = |p: &Value| preview::inspect(serde_json::from_value(p.clone()).unwrap());
    p["production"]["cues"] =
        parsed(include_str!("../../../songs/row-home/cues.json"))["cues"].clone();
    let base = inspect(&p).unwrap();
    let join = json!({"source":["2:0","2:1"],"reading":"row"});
    p["articulation"] = json!({"syllables":[{},{},{}],"mappings":[join]});
    let joined = inspect(&p).unwrap();
    assert_eq!(joined[0]["notes"], 2);
    assert!(
        joined[0]["cues"]["second-row"].as_f64().unwrap()
            < base[0]["cues"]["second-row"].as_f64().unwrap()
    );
    assert_eq!(joined[0]["cues"]["interlude"], base[0]["cues"]["interlude"]);
    p["production"]["cues"]["bad"] = json!({"word":"missing"});
    assert!(inspect(&p).is_err());
    p["production"]["cues"]
        .as_object_mut()
        .unwrap()
        .remove("bad");
    assert_eq!(joined[1]["joined"], "2:1");
    assert_eq!(joined[2]["source"], "2:2");
    p["articulation"]["syllables"][1] = json!({"delivery":{"gain_db":0}});
    assert!(inspect(&p).is_err());
    p["articulation"]["mappings"][0]["set_aside"] = json!(true);
    assert_eq!(inspect(&p).unwrap(), joined);
    p["articulation"]["syllables"][1] = json!({});
    let boundary = json!({"source":["2:0","2:1"],"division":[1,3]});
    p["articulation"]["mappings"] = json!([boundary]);
    let moved = inspect(&p).unwrap();
    assert_eq!(moved[1]["notes"], 2);
    assert_eq!(
        moved[0]["units"][0]["notes"][0]["end"],
        moved[1]["units"][0]["notes"][0]["start"]
    );
    for bad in [
        json!([join, boundary]),
        json!([{"source":["2:0","2:2"],"reading":"row"}]),
        json!([{"source":["4:0"],"reading":"ro-w","division":[1,2]}]),
        json!([{"source":["2:0"],"reading":"row","division":[1,2]}]),
    ] {
        p["articulation"]["mappings"] = bad;
        assert!(inspect(&p).is_err());
    }
}

#[test]
fn singer_parameters_reach_the_voice() {
    let render = |p: Value| preview::render(serde_json::from_value(p).unwrap()).unwrap();
    let mut p = phrase(2);
    p["profile"] = parsed(include_str!("../../../singers/tenor/profile.json"));
    p["compiled"] = json!(include_bytes!("../../../singers/tenor/compiled.voice").as_slice());
    p["lexicon"] = json!("row R FLEECE1\nhome HH FLEECE1 M");
    p["transpose"] = json!(6);
    let original = render(p.clone());
    let mut missing = Vec::new();
    for (key, value) in [
        ("/register_rd_delta", 0.),
        ("/variation_seed", 0.),
        ("/breath_noise_ratio", 0.3),
        ("/model_defaults/ftune", 0.),
    ] {
        let mut changed = p.clone();
        *changed["profile"].pointer_mut(key).unwrap() = json!(value);
        if render(changed) == original {
            missing.push(key)
        }
    }
    assert!(missing.is_empty(), "ignored settings {missing:?}");
}

#[test]
fn persona_and_slide_follow_the_written_anchor() {
    let mut p = row_home();
    let render = |v: &Value| preview::render(serde_json::from_value(v.clone()).unwrap());
    let plain = render(&p).unwrap();
    p["production"]["performance"]["personas"] = json!({"2:0":{"controls":{"age":1}}});
    assert!(plain != render(&p).unwrap());
    p["production"]["performance"]["personas"] = json!({});
    p["production"]["performance"]["phrases"][0]["syllables"] =
        json!({"2:0":{"pitch_slide_semitones":4}});
    assert!(plain != render(&p).unwrap());
    p["profile"]["agility_semitones_per_second"] = json!(1);
    assert!(render(&p).unwrap_err().contains("agility"));
}

#[test]
fn final_stretch_preserves_the_lead_in_and_both_earlier_vowels() {
    let mut p = row_home();
    p["profile"] = parsed(include_str!("../../../singers/bass/profile.json"));
    p["compiled"] = json!(include_bytes!("../../../singers/bass/compiled.voice").as_slice());
    p["transpose"] = json!(-4);
    let render = |v: &Value| preview::render(serde_json::from_value(v.clone()).unwrap()).unwrap();
    let original = render(&p);
    p["production"]["performance"]["phrases"][0]["tempo"]["final_stretch"] = json!(1.001);
    let extended = render(&p);
    assert_eq!(extended.len() - original.len(), 31);
    let first = original
        .iter()
        .zip(&extended)
        .position(|(a, b)| a != b)
        .unwrap();
    // Both “Row” nuclei precede the transition into “home” at 1.8 s.
    assert!(first >= 79_380, "first difference at sample {first}");
}
