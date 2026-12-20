//! Read sounding degrees independently of the displayed harmony text.
use super::*;

fn spelling(n: Node<'_>, step: &'static str, alter: &'static str) -> Result<String, String> {
    let letter = one(n, step)?;
    let change = integer(field(n, alter).unwrap_or("0"))?;
    let suffix = match change {
        -2 => "bb",
        -1 => "b",
        0 => "",
        1 => "#",
        2 => "##",
        _ => return Err("unsupported chord alteration".into()),
    };
    Ok(format!("{}{suffix}", text(letter)))
}
pub(super) fn read(n: Node<'_>, pos: Position, staff: u32) -> Result<Chord, String> {
    let root = spelling(one(n, "root")?, "root-step", "root-alter")?;
    let bass = child(n, "bass")
        .map(|b| spelling(b, "bass-step", "bass-alter").map(|s| format!("/{s}")))
        .transpose()?
        .unwrap_or_default();
    let kind = one(n, "kind")?;
    let quality = match text(kind) {
        "major" => "",
        "minor" => "m",
        "augmented" => "aug",
        "diminished" => "dim",
        "major-sixth" => "6",
        "minor-sixth" => "m6",
        "dominant" => "7",
        "major-seventh" => "maj7",
        "minor-seventh" => "m7",
        "diminished-seventh" => "dim7",
        "augmented-seventh" => "aug7",
        "half-diminished" => "m7b5",
        "major-minor" => "mMaj7",
        "suspended-second" => "sus2",
        "suspended-fourth" => "sus4",
        "power" => "5",
        "dominant-ninth" => "9",
        "major-ninth" => "maj9",
        "minor-ninth" => "m9",
        "dominant-11th" => "11",
        "major-11th" => "maj11",
        "minor-11th" => "m11",
        "dominant-13th" => "13",
        "major-13th" => "maj13",
        "minor-13th" => "m13",
        name => return Err(format!("unsupported chord kind {name}")),
    };
    let mut display = kind.attribute("text").unwrap_or(quality).to_owned();
    let mut sound = quality.to_owned();
    for degree in children(n, "degree") {
        let number = text(one(degree, "degree-value")?);
        let alteration = match field(degree, "degree-alter").unwrap_or("0") {
            "0" => "",
            "1" => "#",
            "-1" => "b",
            _ => return Err("unsupported degree alteration".into()),
        };
        let prefix = match text(one(degree, "degree-type")?) {
            "subtract" => "no",
            "add" if alteration.is_empty() => "add",
            "add" | "alter" => alteration,
            _ => return Err("invalid degree type".into()),
        };
        let suffix = format!("{prefix}{number}");
        sound.push_str(&suffix);
        if degree.attribute("print-object") != Some("no") {
            display.push_str(&suffix)
        }
    }
    let mut chord = harmony::chord(&format!("{root}{sound}{bass}"), pos)?;
    chord.symbol = format!("{root}{display}{bass}");
    chord.staff = staff;
    Ok(chord)
}
