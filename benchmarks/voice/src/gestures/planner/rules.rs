//! Propose connected-speech and timing changes using the saved rule catalogue.

use super::{Phone, Syllable, strings};
use crate::Packet;

const NAMES: [&str; 14] = [
    "weak-forms",
    "td-deletion",
    "td-prevocalic",
    "degemination",
    "place-assimilation",
    "yod-coalescence",
    "syllabic-sonorant",
    "linking-glide",
    "fit",
    "borrow-vowel-time",
    "shorten-consonants",
    "vowel-undershoot",
    "final-stop-release",
    "final-stop-hold",
];

pub(super) struct Rule {
    pub id: usize,
    stress: u32,
    pub cost: f64,
    a: f64,
    b: f64,
    tables: Vec<Vec<String>>,
    pub permission: Vec<u32>,
}

impl Rule {
    pub(super) fn decode(input: &mut Packet<'_>, words: usize) -> Result<Self, &'static str> {
        let [id, stress, count] = input.u32s()?;
        let id = id as usize;
        let expected = [1, 2, 1, 0, 1, 1, 3, 2, 0, 0, 0, 0, 0, 0];
        if expected.get(id) != Some(&count) {
            return Err("invalid phoneme rule");
        }
        let [cost, a, b] = input.f64s()?;
        let tables = (0..count)
            .map(|_| strings(input))
            .collect::<Result<Vec<_>, _>>()?;
        let permission = (0..words)
            .map(|_| input.u32s().map(|[x]| x))
            .collect::<Result<Vec<_>, _>>()?;
        Ok(Self {
            id,
            stress,
            cost,
            a,
            b,
            tables,
            permission,
        })
    }

    pub(super) fn name(&self) -> &'static str {
        NAMES[self.id]
    }

    fn includes(&self, table: usize, value: &str) -> bool {
        self.tables[table].iter().any(|v| v == value)
    }

    pub(super) fn apply(&self, syllables: &mut [Syllable], index: usize) -> bool {
        let last = index + 1 == syllables.len();
        let (first, rest) = syllables.split_at_mut(index + 1);
        let s = &mut first[index];
        if self.stress.checked_shr(s.stress).unwrap_or(0) & 1 == 0 {
            return false;
        }
        let next = rest
            .first_mut()
            .filter(|n| s.final_in_word() && !s.phrase_break() && n.initial());
        let off = s.off.last().map_or("", |p| p.name.as_str());
        let before_off = s.off.iter().rev().nth(1).map_or("", |p| p.name.as_str());
        let stop = matches!(off, "T" | "D");
        let voicing_matches = self.id == 1 && self.includes(0, before_off) == (off == "D");
        match (self.id, next) {
            (0, _) if s.initial() && s.final_in_word() => {
                if let Some(form) = self.tables[0].chunks_exact(4).find(|f| f[0] == s.word) {
                    let (on, off) = (phones(&form[1]), phones(&form[3]));
                    let identical = |a: &[Phone], b: &[Phone]| {
                        a.iter().map(|p| &p.name).eq(b.iter().map(|p| &p.name))
                    };
                    if s.nucleus == form[2] && identical(&s.on, &on) && identical(&s.off, &off) {
                        return false;
                    }
                    s.on = on;
                    s.off = off;
                    s.nucleus = form[2].clone();
                } else {
                    return false;
                }
            }
            (1, Some(next))
                if stop
                    && !before_off.is_empty()
                    && voicing_matches
                    && next
                        .on
                        .first()
                        .is_some_and(|phone| !self.includes(1, &phone.name)) =>
            {
                s.off.pop();
            }
            (2, Some(next))
                if stop
                    && !before_off.is_empty()
                    && self.includes(0, before_off)
                    && next.on.is_empty() =>
            {
                s.off.pop();
            }
            (3, Some(next))
                if !(off.is_empty() || s.carrier && s.off.len() == 1)
                    && next.on.first().is_some_and(|phone| phone.name == off) =>
            {
                s.off.pop();
                next.on[0].multiplier *= self.a;
            }
            (4, Some(next)) if !off.is_empty() => {
                let front = next.on.first().map_or("", |p| p.name.as_str());
                let Some(row) = self.tables[0]
                    .chunks_exact(3)
                    .find(|r| r[0] == off && r[1] == front)
                else {
                    return false;
                };
                s.off.last_mut().unwrap().name = row[2].clone();
            }
            (5, Some(next)) if next.on.first().is_some_and(|p| p.name == "Y") => {
                let Some(row) = self.tables[0].chunks_exact(2).find(|r| r[0] == off) else {
                    return false;
                };
                s.off.pop();
                next.on[0].name = row[1].clone();
            }
            (6, _)
                if !s.initial()
                    && !s.carrier
                    && self.includes(0, &s.nucleus)
                    && s.on.last().is_some_and(|p| self.includes(1, &p.name))
                    && s.off.first().is_some_and(|p| self.includes(2, &p.name)) =>
            {
                s.carrier = true;
            }
            (7, Some(next)) if s.off.is_empty() && next.on.is_empty() => {
                let glide = if self.includes(0, &s.nucleus) {
                    "Y"
                } else if self.includes(1, &s.nucleus) {
                    "W"
                } else {
                    return false;
                };
                next.on.push(Phone {
                    name: glide.to_owned(),
                    multiplier: self.a,
                });
            }
            (8, _) if !s.on.is_empty() || !s.off.is_empty() => s.fit = Some(self.a),
            (9, _) if !s.off.is_empty() => s.borrow_floor = Some(self.a),
            (10, _) if !s.off.is_empty() => s.shorten = Some((self.a, self.b)),
            (11, _) => s.undershoot = true,
            (12, _) if last && matches!(off, "B" | "D" | "G") => s.release = true,
            (13, _) if last && matches!(off, "B" | "D" | "G") => s.final_hold = Some(self.a),
            _ => return false,
        }
        true
    }
}

fn phones(list: &str) -> Vec<Phone> {
    list.split_whitespace()
        .map(|p| Phone::new(p.to_owned()))
        .collect()
}
