//! Partwise MusicXML. Each part owns a cursor measured in exact quarter notes.
mod archive;
mod chords;
mod marks;
use marks::{dynamic_mark, mark};
mod note;
use super::*;
pub(super) use archive::archive;
use roxmltree::{Document, ParsingOptions};
use std::collections::BTreeMap;
type Node<'a> = roxmltree::Node<'a, 'a>;

fn error(e: impl std::fmt::Display) -> String {
    e.to_string()
}
fn document(text: &str, limit: u32) -> Result<Document<'_>, String> {
    // A conventional external DOCTYPE names a schema. Never load it or define entities.
    if text.contains("<!ENTITY")
        || text
            .split_once("<!DOCTYPE")
            .is_some_and(|(_, tail)| tail.split('>').next().unwrap().contains('['))
    {
        return Err("internal DTD subsets and entities are unsupported".into());
    }
    Document::parse_with_options(
        text,
        ParsingOptions {
            allow_dtd: true,
            nodes_limit: limit,
            ..Default::default()
        },
    )
    .map_err(error)
}
fn tag(n: Node<'_>) -> &str {
    n.tag_name().name()
}
fn elements(n: Node<'_>) -> impl Iterator<Item = Node<'_>> {
    n.children().filter(|c| c.is_element())
}
fn children<'a>(n: Node<'a>, name: &'static str) -> impl Iterator<Item = Node<'a>> {
    elements(n).filter(move |&c| tag(c) == name)
}
fn child<'a>(n: Node<'a>, name: &'static str) -> Option<Node<'a>> {
    children(n, name).next()
}
fn one<'a>(n: Node<'a>, name: &'static str) -> Result<Node<'a>, String> {
    let mut iter = children(n, name);
    let first = iter.next().ok_or_else(|| format!("missing {name}"))?;
    if iter.next().is_some() {
        return Err(format!("duplicate {name}"));
    }
    Ok(first)
}
fn text(n: Node<'_>) -> &str {
    n.text().unwrap_or("").trim()
}
fn field<'a>(n: Node<'a>, name: &'static str) -> Option<&'a str> {
    child(n, name).map(text)
}
fn attr<'a>(n: Node<'a>, name: &str) -> Result<&'a str, String> {
    n.attribute(name)
        .filter(|v| !v.trim().is_empty())
        .ok_or_else(|| format!("missing {name} on {}", tag(n)))
}
fn located<T>(source: &str, node: Node<'_>, value: T) -> Located<T> {
    Located::new(
        value,
        Span {
            starts_lyric_line: false,
            source: source.into(),
            bytes: node.range(),
        },
    )
}
fn integer(s: &str) -> Result<i64, String> {
    s.parse().map_err(|_| format!("invalid integer {s:?}"))
}
fn positive(s: &str) -> Result<i64, String> {
    let value = integer(s)?;
    if value <= 0 {
        return Err(format!("expected positive value, found {s}"));
    }
    Ok(value)
}
fn duration(node: Node<'_>, divisions: i64) -> Result<Fraction, String> {
    Fraction::new(positive(text(one(node, "duration")?))?, divisions)
}
fn staff(node: Node<'_>) -> Result<u32, String> {
    u32::try_from(positive(field(node, "staff").unwrap_or("1"))?).map_err(error)
}

pub(super) fn read(source: &str, input: &str) -> Result<Score, String> {
    let doc = document(input, 500_000)?;
    let root = doc.root_element();
    if tag(root) != "score-partwise" {
        return Err("expected score-partwise MusicXML".into());
    }
    for e in elements(root) {
        if !matches!(
            tag(e),
            "work"
                | "movement-number"
                | "movement-title"
                | "identification"
                | "defaults"
                | "credit"
                | "part-list"
                | "part"
        ) {
            return Err(format!("unsupported score element {}", tag(e)));
        }
    }
    let title = child(root, "work")
        .and_then(|w| field(w, "work-title"))
        .or_else(|| field(root, "movement-title"))
        .unwrap_or("")
        .into();
    let mut names = BTreeMap::new();
    for spec in children(one(root, "part-list")?, "score-part") {
        let id = attr(spec, "id")?;
        if names
            .insert(id, field(spec, "part-name").unwrap_or(""))
            .is_some()
        {
            return Err(format!("duplicate part ID {id}"));
        }
    }
    let mut parts = vec![];
    for part in children(root, "part") {
        let id = attr(part, "id")?;
        let name = names
            .remove(id)
            .ok_or_else(|| format!("undeclared or duplicate part {id}"))?;
        parts.push(read_part(source, part, id, name).map_err(|e| format!("part {id}: {e}"))?);
    }
    if parts.is_empty() || !names.is_empty() {
        return Err("missing score parts".into());
    }
    Ok(Score { title, parts })
}

struct Reader<'a> {
    source: &'a str,
    divisions: i64,
    notes: Vec<Located<Note>>,
    marks: Vec<Located<Mark>>,
    chords: Vec<Located<Chord>>,
    wedges: BTreeMap<(u32, String), usize>,
}

fn read_part(source: &str, part: Node<'_>, id: &str, name: &str) -> Result<Part, String> {
    let mut reader = Reader {
        source,
        divisions: 1,
        notes: vec![],
        marks: vec![],
        chords: vec![],
        wedges: BTreeMap::new(),
    };
    let mut bars = vec![];
    for measure in elements(part) {
        if tag(measure) != "measure" {
            return Err(format!("unsupported part element {}", tag(measure)));
        }
        let label = attr(measure, "number")?;
        let duration = reader.measure(measure, bars.len()).map_err(|e| {
            format!(
                "measure {label} at {}: {e}",
                measure.document().text_pos_at(measure.range().start)
            )
        })?;
        bars.push(located(
            source,
            measure,
            Bar {
                label: label.into(),
                duration,
                implicit: measure.attribute("implicit") == Some("yes"),
            },
        ));
    }
    if !reader.wedges.is_empty() {
        return Err("unclosed hairpin".into());
    }
    let clock = Clock::new(bars)?;
    // A direction at the end of a non-final measure belongs to the next anchor.
    let boundary = |p: &mut Position| {
        if p.bar + 1 < clock.bars().len() && p.beat == clock.bars()[p.bar].value.duration {
            p.bar += 1;
            p.beat = Fraction::default();
        }
    };
    for m in &mut reader.marks {
        boundary(&mut m.value.position);
        if let Some(end) = &mut m.value.end {
            boundary(end)
        }
    }
    for c in &mut reader.chords {
        boundary(&mut c.value.position)
    }
    let part = Part {
        id: id.into(),
        name: name.into(),
        clock,
        notes: reader.notes,
        marks: reader.marks,
        chords: reader.chords,
    };
    part.words()?;
    Ok(part)
}

impl Reader<'_> {
    fn measure(&mut self, measure: Node<'_>, bar: usize) -> Result<Fraction, String> {
        let zero = Fraction::default();
        let mut beat = zero;
        let mut extent = zero;
        let mut last = None;
        let mut furthest = zero;
        for n in elements(measure) {
            let mut pos = Position { bar, beat };
            let previous = last.take();
            match tag(n) {
                "attributes" => self.attributes(n, pos)?,
                "note" => {
                    let length = if child(n, "grace").is_some() {
                        zero
                    } else {
                        duration(n, self.divisions)?
                    };
                    if child(n, "chord").is_some() {
                        pos.beat = previous.ok_or("chord without preceding note")?;
                    } else {
                        beat = beat.add_checked(length)?;
                    }
                    last = Some(pos.beat);
                    extent = extent.max(pos.beat.add_checked(length)?);
                    self.note(n, pos, length)?;
                }
                "forward" => {
                    beat = beat.add_checked(duration(n, self.divisions)?)?;
                    extent = extent.max(beat);
                }
                "backup" => {
                    beat = beat.sub_checked(duration(n, self.divisions)?)?;
                    if beat < zero {
                        return Err("backup before measure start".into());
                    }
                }
                "harmony" | "direction" | "sound" => {
                    let offset =
                        Fraction::new(integer(field(n, "offset").unwrap_or("0"))?, self.divisions)?;
                    pos.beat = beat.add_checked(offset)?;
                    if pos.beat < zero {
                        return Err("negative direction position".into());
                    }
                    furthest = furthest.max(pos.beat);
                    self.direction(n, pos)?;
                }
                "print" => (),
                "barline" => {
                    for item in elements(n) {
                        match tag(item) {
                            "bar-style" => (),
                            "repeat" => {
                                let direction = attr(item, "direction")?;
                                if !matches!(direction, "forward" | "backward") {
                                    return Err("invalid repeat direction".into());
                                }
                                let times = positive(item.attribute("times").unwrap_or("2"))?;
                                self.marks.push(located(
                                    self.source,
                                    item,
                                    mark(pos, "repeat", &format!("{direction} {times}"), 0),
                                ));
                            }
                            other => return Err(format!("unsupported barline {other}")),
                        }
                    }
                }
                name => return Err(format!("unsupported measure element {name}")),
            }
        }
        if extent == zero || furthest > extent {
            return Err("invalid measure extent".into());
        }
        Ok(extent)
    }
}
