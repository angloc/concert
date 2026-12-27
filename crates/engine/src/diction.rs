//! Pronunciation and syllable boundaries from Concert's authored accent and lexicon.
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

const VOWELS: &str = "AA AE AH AO AW AY EH ER EY IH IY OW OH OY UH UW A AX E_MONO LOT_ROUNDED GOOSE_CENTRAL GOAT_CENTRAL NEAR_GLIDE SQUARE_GLIDE CURE_GLIDE";
const CONSONANTS: &str =
    "P B T D K G CH JH F V TH DH S Z SH ZH HH M N NG L R W Y T_DENTAL D_DENTAL X WH";
const ONSETS: &str = "P.L P.R B.L B.R T.R D.R K.L K.R G.L G.R F.L F.R TH.R SH.R T.W D.W K.W G.W TH.W S.W S.P S.T S.K S.M S.N S.L S.F S.P.L S.P.R S.T.R S.K.R S.K.W S.P.Y S.K.Y P.Y B.Y F.Y V.Y M.Y K.Y G.Y HH.Y";

fn contains(inventory: &str, phone: &str) -> bool {
    inventory.split_ascii_whitespace().any(|item| item == phone)
}

fn legal_onset(cluster: &[String]) -> bool {
    match cluster {
        [] => true,
        [single] => single != "NG",
        _ => ONSETS.split_ascii_whitespace().any(|onset| {
            onset
                .split('.')
                .eq(cluster.iter().map(|phone| match phone.as_str() {
                    "T_DENTAL" => "TH",
                    "D_DENTAL" => "D",
                    "WH" => "W",
                    other => other,
                }))
        }),
    }
}

type PhoneMap = BTreeMap<String, Vec<String>>;
#[derive(Clone, PartialEq, Deserialize)]
pub struct Accent {
    vowels: PhoneMap,
    #[serde(default)]
    consonants: PhoneMap,
    #[serde(default)]
    rhotic: bool,
    #[serde(default)]
    pub(crate) linking_r: bool,
    r_optional: Option<String>,
    #[serde(default)]
    word_final_after_vowel: BTreeMap<String, String>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Syllable {
    pub onset: Vec<String>,
    pub nucleus: String,
    pub coda: Vec<String>,
    pub stress: u8,
}

impl Syllable {
    // Dropping a glide can make the preceding consonant a legal onset.
    pub(crate) fn redistribute(&mut self, next: &mut Self) {
        while let Some(last) = self.coda.pop() {
            next.onset.insert(0, last);
            if !legal_onset(&next.onset) {
                self.coda.push(next.onset.remove(0));
                break;
            }
        }
    }
}

/// A lexical decision made before timing, emphasis or musical accent.
pub struct Pronunciation {
    pub syllables: Vec<Syllable>,
    pub links_next: bool,
    pub weak: bool,
}

pub struct Lexicon<'a>(BTreeMap<&'a str, Vec<&'a str>>);
impl<'a> Lexicon<'a> {
    pub fn parse(source: &'a str) -> Result<Self, String> {
        let mut words = BTreeMap::new();
        for line in source.lines() {
            let mut tokens = line.split('#').next().unwrap_or("").split_whitespace();
            if let Some(word) = tokens.next()
                && words.insert(word, tokens.collect()).is_some()
            {
                return Err(format!("duplicate lexicon entry: {word}"));
            }
        }
        Ok(Self(words))
    }
    /// A weak form requires a complete, unstressed monosyllabic function word.
    // Only suggest a contraction that this singer can actually pronounce.
    pub(crate) fn contraction(&self, left: &str, right: &str, accent: &Accent) -> Option<String> {
        let suffix = match right {
            "am" => "m",
            "are" => "re",
            "is" | "has" => "s",
            "have" => "ve",
            "will" => "ll",
            "would" | "had" => "d",
            _ => return None,
        };
        let key = format!("{left}'{suffix}");
        (self.resolve_word(&key, accent).ok()?.syllables.len() == 1).then_some(key)
    }

    pub fn resolve_word(&self, word: &str, accent: &Accent) -> Result<Pronunciation, String> {
        let (syllables, links_next) = self.pronounce(word, accent)?;
        let weak = matches!(syllables.as_slice(), [Syllable { stress: 0, .. }])
            && contains(
                "the and are in or as to am an at for that it's with",
                &word.to_lowercase(),
            );
        Ok(Pronunciation {
            syllables,
            links_next,
            weak,
        })
    }

    pub fn pronounce(&self, word: &str, accent: &Accent) -> Result<(Vec<Syllable>, bool), String> {
        let tokens = self
            .0
            .get(word.to_lowercase().as_str())
            .ok_or_else(|| format!("word not in lexicon: {word}"))?;
        let mut phones = Vec::new();
        let mut nuclei = Vec::new();
        let mut last = "";
        for &token in tokens {
            last = token;
            if let Some(base) = token.strip_suffix(|c: char| c.is_ascii_digit())
                && let Some(mapping) = accent.vowels.get(base)
            {
                last = base;
                let stress = token.as_bytes()[token.len() - 1] - b'0';
                if stress > 2 {
                    return Err(format!("invalid stress: {token}"));
                }
                let mut found = false;
                for phone in mapping {
                    if contains(VOWELS, phone) {
                        if found {
                            return Err(format!("multiple nuclei for {base}"));
                        }
                        nuclei.push((phones.len(), stress));
                        found = true;
                    } else if !contains(CONSONANTS, phone) {
                        return Err(format!("unknown phone: {phone}"));
                    }
                    phones.push(phone.clone());
                }
                if !found {
                    return Err(format!("missing nucleus for {base}"));
                }
            } else if token == "(r)" {
                if accent.rhotic {
                    phones.push(accent.r_phone().into());
                }
            } else if contains(CONSONANTS, token) {
                if let Some(mapping) = accent.consonants.get(token) {
                    phones.extend(mapping.iter().cloned());
                } else {
                    phones.push(token.into());
                }
            } else {
                return Err(format!("invalid lexical symbol: {token}"));
            }
        }
        if nuclei.is_empty() {
            return Err(format!("no vowel in {word}"));
        }
        if phones.len() >= 2 && contains(VOWELS, &phones[phones.len() - 2]) {
            let final_phone = phones.last_mut().unwrap();
            if let Some(replacement) = accent.word_final_after_vowel.get(final_phone) {
                *final_phone = replacement.clone();
            }
        }
        let mut start = 0;
        let mut syllables = Vec::new();
        for (i, &(vowel, stress)) in nuclei.iter().enumerate() {
            let mut end = phones.len();
            if let Some(&(next, _)) = nuclei.get(i + 1) {
                end = vowel + 1;
                while !legal_onset(&phones[end..next]) {
                    end += 1;
                }
            }
            syllables.push(Syllable {
                onset: phones[start..vowel].to_vec(),
                nucleus: phones[vowel].clone(),
                coda: phones[vowel + 1..end].to_vec(),
                stress,
            });
            start = end;
        }
        Ok((
            syllables,
            accent.linking_r
                && contains("(r) NEAR SQUARE START NORTH FORCE CURE NURSE lettER", last),
        ))
    }
}
impl Accent {
    pub(crate) fn targets(&self) -> Vec<&str> {
        let mut names: Vec<_> = self
            .vowels
            .keys()
            .map(String::as_str)
            .filter(|name| self.target(name).is_ok())
            .collect();
        names.sort_unstable();
        names
    }

    pub(crate) fn target(&self, set: &str) -> Result<String, String> {
        match self.vowels.get(set).map(Vec::as_slice) {
            Some([phone]) if contains(VOWELS, phone) && !concert_voice::is_diphthong(phone) => {
                Ok(phone.clone())
            }
            _ => Err(format!("expected a single vowel target for {set}")),
        }
    }

    pub fn r_phone(&self) -> &str {
        self.r_optional.as_deref().unwrap_or("R")
    }
}
