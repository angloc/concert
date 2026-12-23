use concert_engine::{PhraseSources, resolve, timing::plan};
use serde_json::{Value, json};

fn line(bar: usize, settings: Value) -> PhraseSources {
    serde_json::from_value(json!({
        "abc":include_str!("../../../songs/leaving-of-liverpool/score.abc"),
        "voice":"V","start":[bar,0],"end":[bar+2,0],
        "lexicon":include_str!("../../../songs/leaving-of-liverpool/lexicon.txt"),
        "accent":serde_json::from_str::<Value>(include_str!("../../../accents/scouse.json")).unwrap(),
        "articulation":settings
    })).unwrap()
}

#[test]
fn stress_and_glide_release_time_without_moving_the_notes() {
    for bar in [7, 19] {
        let mut measures = vec![];
        let original = plan(&line(bar, Value::Null)).unwrap();
        for stress in [false, true] {
            for glides in [false, true] {
                let src = line(bar, json!({"stress":stress,"glides":glides}));
                let events = plan(&src).unwrap();
                assert_eq!(events.len(), original.len());
                for (new, old) in events.iter().zip(&original) {
                    assert_eq!((&new.ph, new.syl, new.role), (&old.ph, old.syl, old.role));
                    if new.role == "nuc" {
                        assert_eq!(new.t0, old.t0)
                    }
                    assert!(new.t1 > new.t0);
                }
                let length = |syl, role| {
                    let g = events
                        .iter()
                        .find(|g| g.syl == syl && g.role == role)
                        .unwrap();
                    g.t1 - g.t0
                };
                measures.push((length(7, "nuc"), length(8, "on")));
                if !stress && !glides {
                    assert_eq!(events, original)
                }
            }
        }
        let [base, glide, stress, both] = measures[..] else {
            unreachable!()
        };
        assert!(stress.0 > base.0 && glide.0 > base.0 && both.0 > stress.0 && both.0 > glide.0);
        assert!(glide.1 < base.1 && glide.1 == both.1);
    }
}

fn edited(i: usize, choice: Value) -> PhraseSources {
    let mut choices = vec![json!({}); 9];
    choices[i] = choice;
    line(7, json!({"syllables":choices}))
}

#[test]
fn a_local_primary_replaces_the_inherited_primary_but_keeps_lexical_stress() {
    let src = edited(5, json!({"stress":"primary","emphasis":"subdued"}));
    let result = serde_json::to_value(resolve(&src).unwrap()).unwrap();
    assert_eq!(result[5]["articulation"]["stress"], "primary");
    assert_eq!(result[7]["articulation"]["stress"], "unstressed");
    assert_eq!(result[7]["phones"]["stress"], 1);
    assert_eq!(result[5]["articulation"]["emphasis"], "subdued");
    assert_eq!(result[4]["weak"], true);
    let marked = edited(4, json!({"emphasis":"strongly-emphasised"}));
    assert!(!resolve(&marked).unwrap()[4].weak);
}

#[test]
fn choices_cannot_silently_add_vowels_or_move_assignments() {
    for src in [
        edited(8, json!({"connection":"separate"})),
        edited(6, json!({"connection":"glide"})),
        edited(6, json!({"transition":"later"})),
        line(7, json!({"syllables":[{}]})),
    ] {
        assert!(resolve(&src).is_err());
    }
    let mut choices = vec![json!({}); 9];
    choices[6] = json!({"stress":"primary"});
    choices[7] = choices[6].clone();
    assert!(resolve(&line(7, json!({"syllables":choices}))).is_err());
}

#[test]
fn a_turn_needs_time_for_both_shapes() {
    let mut src = line(7, json!({"syllables":[{"transition":"earlier"}]}));
    src.abc = "Q:1/4=120\nL:1/4\nK:C\n[V:V] C/64\nw: I".into();
    src.start = (1, 0.);
    src.end = None;
    assert!(plan(&src).unwrap_err().contains("transition"));
}

#[test]
fn two_separate_vowels_require_their_own_notes() {
    let mut choices = vec![json!({}); 10];
    choices[9] = json!({"connection":"separate"});
    let mut src = line(7, json!({"syllables":choices}));
    src.abc = src
        .abc
        .replace("D,2 C3 B, G,2 |", "D,2 C3 B, G, G, |")
        .replace("Cal-i-for-nia", "Cal-i-for-ni-a");
    assert!(resolve(&src).is_err());
    src.lexicon = src
        .lexicon
        .replace("F NORTH1 N Y commA0", "F NORTH1 N happY0 commA0");
    let events = plan(&src).unwrap();
    let nuclei: Vec<_> = events.iter().filter(|s| s.role == "nuc").collect();
    assert_eq!(nuclei.len(), 10);
    assert_eq!(nuclei[8].ph, "IY");
    assert!(nuclei[8].t1 <= nuclei[9].t0);
}

#[test]
fn explicit_light_and_secondary_stress_survive_a_quiet_edit() {
    let mut src = edited(7, json!({"stress":"secondary","emphasis":"emphasised"}));
    let mut src_light = edited(7, json!({"stress":"unstressed"}));
    let edits = json!({"syllables":([0.,0.5,1.,2.5,3.,4.,5.,6.5,7.].map(|beat|json!({"beat":beat,"level":"pp"})))});
    src.edit = Some(serde_json::from_value(edits).unwrap());
    src_light.edit = src.edit.clone();
    let secondary = plan(&src).unwrap();
    let light = plan(&src_light).unwrap();
    let vowel = |s: &Vec<concert_engine::timing::Segment>| {
        s.iter().find(|s| s.syl == 7 && s.role == "nuc").unwrap().t1
    };
    assert!(vowel(&secondary) > vowel(&light));
}

#[test]
fn marked_readings_validate_the_written_word_and_move_stress() {
    let src = edited(5, json!({"reading":"Cál-i-for-nia"}));
    let out = serde_json::to_value(resolve(&src).unwrap()).unwrap();
    assert_eq!(out[5]["articulation"]["stress"], "primary");
    assert_eq!(out[7]["articulation"]["stress"], "unstressed");
    for bad in ["Càl-i-fór-ni-a", "Cal-i-for-nio", "Cál-i-fór-nia"] {
        assert!(resolve(&edited(5, json!({"reading":bad}))).is_err());
    }
    assert!(resolve(&edited(6, json!({"reading":"Cal-i-for-nia"}))).is_err());
    assert!(
        resolve(&edited(
            5,
            json!({"reading":"Cál-i-for-nia","stress":"secondary"})
        ))
        .is_err()
    );
}

#[test]
fn word_emphasis_follows_stress_and_respects_syllable_exceptions() {
    let mut choices = vec![json!({}); 9];
    choices[5] = json!({"word_emphasis":"strongly-emphasised"});
    let inspect = |choices: &[Value]| {
        let src = line(7, json!({"syllables":choices}));
        serde_json::to_value(resolve(&src).unwrap()).unwrap()
    };
    let inherited = inspect(&choices);
    assert_eq!(
        inherited[7]["articulation"]["emphasis"],
        "strongly-emphasised"
    );
    assert_eq!(inherited[5]["articulation"]["emphasis"], "normal");
    choices[7] = json!({"emphasis":"subdued"});
    let quiet = inspect(&choices);
    assert_eq!(quiet[7]["articulation"]["stress"], "primary");
    assert_eq!(quiet[7]["articulation"]["emphasis"], "subdued");
    choices[5]["stress"] = json!("primary");
    let moved = inspect(&choices);
    assert_eq!(moved[5]["articulation"]["emphasis"], "strongly-emphasised");
    assert_eq!(moved[7]["articulation"]["stress"], "unstressed");
    choices[5]["emphasis"] = json!("normal");
    assert_eq!(inspect(&choices)[5]["articulation"]["emphasis"], "normal");
    assert!(resolve(&edited(6, json!({"word_emphasis":"emphasised"}))).is_err());
}
