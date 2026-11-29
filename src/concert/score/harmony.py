"""Interpret chord spellings and their MusicXML harmony equivalents."""

import re
from xml.etree.ElementTree import Element, SubElement

from .model import Chord, Position

_PITCH = r"[A-G][b#♭♯]*"
_SYMBOL = re.compile(rf"(?P<root>{_PITCH})(?P<quality>[^\"]*?)(?:/(?P<bass>{_PITCH}))?")
_DEGREE = re.compile(r"(add|no)?([b#]?)(13|11|9|7|6|5|4|3|2)")
_NATURAL = dict(zip("CDEFGAB", (0, 2, 4, 5, 7, 9, 11)))
_SCALE = (0, 2, 4, 5, 7, 9, 11)
_KINDS = {
    "major": ("", {1: 0, 3: 0, 5: 0}),
    "minor": ("m", {1: 0, 3: -1, 5: 0}),
    "augmented": ("aug", {1: 0, 3: 0, 5: 1}),
    "diminished": ("dim", {1: 0, 3: -1, 5: -1}),
    "major-sixth": ("6", {1: 0, 3: 0, 5: 0, 6: 0}),
    "minor-sixth": ("m6", {1: 0, 3: -1, 5: 0, 6: 0}),
    "dominant": ("7", {1: 0, 3: 0, 5: 0, 7: -1}),
    "major-seventh": ("maj7", {1: 0, 3: 0, 5: 0, 7: 0}),
    "minor-seventh": ("m7", {1: 0, 3: -1, 5: 0, 7: -1}),
    "diminished-seventh": ("dim7", {1: 0, 3: -1, 5: -1, 7: -2}),
    "augmented-seventh": ("aug7", {1: 0, 3: 0, 5: 1, 7: -1}),
    "half-diminished": ("m7b5", {1: 0, 3: -1, 5: -1, 7: -1}),
    "major-minor": ("mMaj7", {1: 0, 3: -1, 5: 0, 7: 0}),
    "suspended-second": ("sus2", {1: 0, 2: 0, 5: 0}),
    "suspended-fourth": ("sus4", {1: 0, 4: 0, 5: 0}),
    "power": ("5", {1: 0, 5: 0}),
}
for _prefix, _seven in (
    ("dominant", "dominant"),
    ("major", "major-seventh"),
    ("minor", "minor-seventh"),
):
    _label, _base = _KINDS[_seven]
    for _name, _degree in (("ninth", 9), ("11th", 11), ("13th", 13)):
        _KINDS[f"{_prefix}-{_name}"] = (
            _label[:-1] + str(_degree),
            _base | dict.fromkeys(range(9, _degree + 1, 2), 0),
        )

_SUFFIXES = {suffix: kind for kind, (suffix, _) in _KINDS.items()}
_SUFFIXES.update(
    {
        "maj": "major",
        "M": "major",
        "min": "minor",
        "-": "minor",
        "+": "augmented",
        "o": "diminished",
        "°": "diminished",
        "ø": "half-diminished",
        "ø7": "half-diminished",
        "sus": "suspended-fourth",
    }
)


def _ascii(value: str) -> str:
    return value.replace("♭", "b").replace("♯", "#")


def _pitch(name: str) -> int:
    name = _ascii(name)
    return (_NATURAL[name[0]] + name.count("#") - name.count("b")) % 12


def _quality(quality: str) -> tuple[str, dict[int, int]]:
    suffix = _ascii(quality).replace("(", "").replace(")", "").replace(",", "")
    special = {
        "6/9": ("6", "add9"),
        "m6/9": ("m6", "add9"),
        "7sus": ("sus4", "b7"),
        "7sus4": ("sus4", "b7"),
        "7sus2": ("sus2", "b7"),
    }
    if suffix in special:
        base, suffix = special[suffix]
    else:
        base = max((s for s in _SUFFIXES if suffix.startswith(s)), key=len)
        suffix = suffix[len(base) :]
    kind = _SUFFIXES[base]
    degrees = _KINDS[kind][1].copy()
    while suffix:
        match = _DEGREE.match(suffix)
        if match is None:
            raise ValueError(f"Unsupported chord quality {quality!r}")
        operation, accidental, number = match.groups()
        if operation == "no":
            degrees.pop(int(number), None)
        else:
            degrees[int(number)] = accidental.count("#") - accidental.count("b")
        suffix = suffix[match.end() :]
    return kind, degrees


def _xml_pitch(harmony: Element, tag: str, name: str) -> None:
    pitch = SubElement(harmony, tag)
    spelling = _ascii(name)
    step = SubElement(pitch, f"{tag}-step")
    step.text = spelling[0]
    if name != spelling:
        step.set("text", name)
    alteration = spelling.count("#") - spelling.count("b")
    if alteration:
        SubElement(pitch, f"{tag}-alter").text = str(alteration)


def harmony_element(symbol: str) -> Element:
    """Encode a chord spelling as a standard MusicXML harmony element."""
    match = _SYMBOL.fullmatch(symbol)
    if not match:
        raise ValueError(f"Invalid chord symbol {symbol!r}")
    root, quality, bass = match.groups()
    kind, degrees = _quality(quality)
    harmony = Element("harmony")
    _xml_pitch(harmony, "root", root)
    SubElement(harmony, "kind", text=quality).text = kind
    if bass:
        _xml_pitch(harmony, "bass", bass)
    standard = _KINDS[kind][1]
    for number in sorted(standard.keys() | degrees.keys()):
        if standard.get(number) == degrees.get(number):
            continue
        if number not in degrees:
            operation = "subtract"
        else:
            operation = "alter" if number in standard else "add"
        # The kind text already displays every change to the base chord.
        degree = SubElement(harmony, "degree", {"print-object": "no"})
        SubElement(degree, "degree-value").text = str(number)
        SubElement(degree, "degree-alter").text = str(degrees.get(number, 0))
        SubElement(degree, "degree-type").text = operation
    return harmony


def _spelling(harmony: Element, tag: str) -> str:
    step = harmony.find(f"{tag}/{tag}-step")
    alter = int(harmony.findtext(f"{tag}/{tag}-alter", "0"))
    return step.get("text") or ((step.text or "") + "#" * alter + "b" * -alter)


def read_harmony(harmony: Element, position: Position, staff: int) -> Chord | None:
    """Read a rooted chord using MusicXML degrees and its displayed spelling."""
    kind = harmony.find("kind")
    if kind is None or kind.text == "none" or harmony.find("root") is None:
        return None
    if kind.text not in _KINDS and kind.text != "other":
        raise ValueError(f"Unsupported MusicXML harmony kind {kind.text!r}")
    default_quality, standard = _KINDS.get(kind.text, ("", {1: 0}))
    quality = kind.get("text", default_quality)
    degrees = standard.copy()
    for degree in harmony.findall("degree"):
        number = int(degree.findtext("degree-value"))
        alteration = int(degree.findtext("degree-alter", "0"))
        operation = degree.findtext("degree-type")
        accidental = "#" * alteration + "b" * -alteration
        if operation == "subtract":
            degrees.pop(number, None)
            degree_text = f"no{number}"
        else:
            degrees[number] = alteration
            degree_text = (
                "add" if operation == "add" and not accidental else ""
            ) + f"{accidental}{number}"
        if degree.get("print-object") != "no":
            quality += degree_text
    root_name = _spelling(harmony, "root")
    bass_name = _spelling(harmony, "bass") if harmony.find("bass") is not None else ""
    symbol = root_name + quality + (f"/{bass_name}" if bass_name else "")
    root, bass = _pitch(root_name), _pitch(bass_name or root_name)
    pitches = {
        (root + _SCALE[(number - 1) % 7] + alteration) % 12
        for number, alteration in degrees.items()
    }
    return Chord(position, symbol, root, bass, frozenset(pitches | {bass}), staff)
