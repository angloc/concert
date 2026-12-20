//! Concert chord degrees, independent of the notation used for the score.
use super::{Chord, Position};
use std::collections::BTreeMap;

pub(super) fn natural(letter: u8) -> i64 {
    [9, 11, 0, 2, 4, 5, 7][usize::from(letter - b'A')]
}

fn root(s: &mut &str) -> Result<u8, String> {
    let Some(letter @ b'A'..=b'G') = s.bytes().next() else {
        return Err("expected chord root".into());
    };
    *s = &s[1..];
    let mut pitch = natural(letter);
    while s.starts_with(['#', 'b']) {
        pitch += if s.starts_with('#') { 1 } else { -1 };
        *s = &s[1..];
    }
    Ok(pitch.rem_euclid(12) as u8)
}

fn take(s: &mut &str, prefix: &str) -> bool {
    if let Some(rest) = s.strip_prefix(prefix) {
        *s = rest;
        true
    } else {
        false
    }
}

pub(super) fn chord(symbol: &str, position: Position) -> Result<Chord, String> {
    let ascii = symbol.replace('♭', "b").replace('♯', "#");
    let mut s = ascii.as_str();
    let tonic = root(&mut s)?;
    let mut bass = tonic;
    if let Some((quality, mut tail)) = s.rsplit_once('/')
        && tail != "9"
    {
        bass = root(&mut tail)?;
        if !tail.is_empty() {
            return Err("invalid chord bass".into());
        }
        s = quality;
    }
    if s.contains(['(', ')'])
        && !s.split_once('(').is_some_and(|(head, body)| {
            !head.contains(')')
                && body
                    .strip_suffix(')')
                    .is_some_and(|v| !v.is_empty() && !v.contains(['(', ')']))
        })
    {
        return Err(format!("invalid chord modifiers {symbol:?}"));
    }
    let quality = s.replace(['(', ')', ','], "");
    s = &quality;
    let mut degrees = BTreeMap::from([(1, 0), (3, 0), (5, 0)]);
    let mut seventh = -1;
    if take(&mut s, "maj") || take(&mut s, "M") {
        seventh = 0;
    } else if take(&mut s, "dim") || take(&mut s, "o") || take(&mut s, "°") {
        degrees.insert(3, -1);
        degrees.insert(5, -1);
        seventh = -2;
    } else if take(&mut s, "ø") {
        degrees.insert(3, -1);
        degrees.insert(5, -1);
        degrees.insert(7, -1);
    } else if take(&mut s, "aug") || take(&mut s, "+") {
        degrees.insert(5, 1);
    } else if take(&mut s, "min") || take(&mut s, "m") || take(&mut s, "-") {
        degrees.insert(3, -1);
        if take(&mut s, "Maj") {
            seventh = 0;
        }
    } else if take(&mut s, "5") {
        degrees.remove(&3);
    }
    if take(&mut s, "6/9") {
        degrees.insert(6, 0);
        degrees.insert(9, 0);
    } else if let Some(n) = [13, 11, 9, 7]
        .into_iter()
        .find(|n| take(&mut s, &n.to_string()))
    {
        degrees.insert(7, seventh);
        for i in (9..=n).step_by(2) {
            degrees.insert(i, 0);
        }
    }
    if take(&mut s, "sus") {
        degrees.remove(&3);
        let degree = if take(&mut s, "2") {
            2
        } else {
            take(&mut s, "4");
            4
        };
        degrees.insert(degree, 0);
    }
    while !s.is_empty() {
        let omit = take(&mut s, "no");
        if !omit {
            take(&mut s, "add");
        }
        let alteration = if take(&mut s, "b") {
            -1
        } else {
            i64::from(take(&mut s, "#"))
        };
        let degree = [13, 11, 9, 7, 6, 5, 4, 3, 2]
            .into_iter()
            .find(|n| take(&mut s, &n.to_string()))
            .ok_or_else(|| format!("unsupported chord {symbol:?}"))?;
        if omit {
            degrees.remove(&degree);
        } else {
            degrees.insert(degree, alteration);
        }
    }
    let pitch_classes = degrees
        .into_iter()
        .map(|(n, a)| {
            (i64::from(tonic) + [0, 2, 4, 5, 7, 9, 11][(n - 1) % 7] + a).rem_euclid(12) as u8
        })
        .chain([bass])
        .collect();
    Ok(Chord {
        position,
        symbol: symbol.into(),
        root: tonic,
        bass,
        staff: 1,
        pitch_classes,
    })
}
