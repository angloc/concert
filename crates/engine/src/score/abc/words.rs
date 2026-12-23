//! ABC lyrics restart at the music line for each verse. Words can cross lines.
use super::*;

#[derive(Default)]
pub(super) struct Line {
    hyphen: bool,
    last: Option<(usize, usize)>,
}

impl Voice {
    pub(super) fn lyrics(&mut self, input: &Input, mut s: &str) -> Result<(), String> {
        self.verse += 1;
        let line = self.lines.entry(self.verse).or_default();
        let mut cursor: usize = 0;
        let mut first = true;
        while !s.trim_start().is_empty() {
            s = s.trim_start();
            if let Some(tail) = s.strip_prefix('|') {
                let bar = self
                    .sung
                    .get(cursor.saturating_sub(1))
                    .ok_or("no preceding bar")?;
                let bar = self.notes[*bar].value.position.bar;
                while self
                    .sung
                    .get(cursor)
                    .is_some_and(|&i| self.notes[i].value.position.bar == bar)
                {
                    cursor += 1;
                }
                line.last = None;
                s = tail;
                continue;
            }
            let i = *self.sung.get(cursor).ok_or("more syllables than notes")?;
            cursor += 1;
            if let Some(tail) = s.strip_prefix('*') {
                line.last = None;
                s = tail;
                continue;
            }
            let start = s;
            let mut lyric = Lyric {
                verse: self.verse.to_string(),
                text: String::new(),
                syllabic: None,
                extend: None,
            };
            if let Some(tail) = s.strip_prefix('_') {
                let (n, l) = line.last.ok_or("extension without a syllable")?;
                let previous = &mut self.notes[n].value.lyrics[l].value;
                previous.extend = Some(if previous.text.is_empty() {
                    Link::Continue
                } else {
                    Link::Start
                });
                lyric.extend = Some(Link::Stop);
                s = tail;
            } else {
                while let Some(c) = s.chars().next() {
                    if c.is_whitespace() || "-_*|".contains(c) {
                        break;
                    }
                    s = &s[c.len_utf8()..];
                    lyric.text.push(match c {
                        '~' => ' ',
                        '\\' => {
                            s = s.strip_prefix('-').ok_or("unsupported lyric escape")?;
                            '-'
                        }
                        _ => c,
                    });
                }
                if lyric.text.is_empty() {
                    return Err("missing syllable before hyphen".into());
                }
                let next = s.trim_start().starts_with('-');
                if next {
                    s = &s.trim_start()[1..];
                }
                lyric.syllabic = Some(match (line.hyphen, next) {
                    (false, false) => Syllabic::Single,
                    (false, true) => Syllabic::Begin,
                    (true, true) => Syllabic::Middle,
                    (true, false) => Syllabic::End,
                });
                line.hyphen = next;
            }
            let lyrics = &mut self.notes[i].value.lyrics;
            line.last = Some((i, lyrics.len()));
            let mut token = input.located(&start[..start.len() - s.len()], lyric);
            token.span.starts_lyric_line = first
                && matches!(
                    token.value.syllabic,
                    Some(Syllabic::Begin | Syllabic::Single)
                );
            first = false;
            lyrics.push(token);
        }
        Ok(())
    }
}
