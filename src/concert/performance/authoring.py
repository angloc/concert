"""Locate and validate settings in a Concert author's input files."""

import json
from collections.abc import Iterator
from contextlib import contextmanager
from functools import cache
from pathlib import Path
from subprocess import TimeoutExpired
from xml.etree.ElementTree import ParseError

from defusedxml.common import DefusedXmlException
from jsonschema import Draft202012Validator

from concert import ROOT

INPUT_ERRORS = (
    OSError,
    ValueError,
    KeyError,
    StopIteration,
    TimeoutExpired,
    TypeError,
    ParseError,
    DefusedXmlException,
)


def pointer(*fields: str | int) -> str:
    """Encode a document location as a JSON Pointer."""
    return "".join(
        "/" + str(field).replace("~", "~0").replace("/", "~1") for field in fields
    )


class InputError(ValueError):
    """An invalid input with a location in the declaring file."""

    def __init__(self, file: Path, field: str, message: str, code: str) -> None:
        self.file = file
        self.field = field
        self.code = code
        self.message = message
        super().__init__(f"{file}{'#' + field if field else ''}: {message}")


@contextmanager
def at_source(
    file: Path, *fields: str | int, code: str = "invalid-input"
) -> Iterator[None]:
    """Attach the declaring file and field to an input error."""
    try:
        yield
    except InputError:
        raise
    except INPUT_ERRORS as error:
        raise InputError(
            file,
            pointer(*fields),
            str(error) or "Unable to resolve the written score",
            code,
        ) from error


@cache
def _schema(kind: str) -> Draft202012Validator:
    schema = json.loads(Path(ROOT, "shared/schema/authored-v1.schema.json").read_text())
    return Draft202012Validator(schema | {"$ref": f"#/$defs/{kind}"})


def read_document(path: Path, kind: str, *, check: bool = False) -> dict:
    """Read an authored object and optionally check its declared format."""
    with at_source(path):
        data = json.loads(path.read_text())
        if not isinstance(data, dict):
            raise InputError(path, "", "Expected a JSON object", "invalid-setting")
    if check and ("format_version" in data or kind in {"song", "arrangement"}):
        error = next(_schema(kind).iter_errors(data), None)
        if error is not None:
            fields = tuple(error.absolute_path)
            if error.validator == "additionalProperties":
                field = min(error.instance.keys() - error.schema["properties"].keys())
                fields = (*fields, field)
                message = f"Unknown setting {field!r}"
            elif error.validator == "required":
                field = next(
                    field
                    for field in error.schema["required"]
                    if field not in error.instance
                )
                fields = (*fields, field)
                message = f"Missing required setting {field!r}"
            else:
                message = error.message
            raise InputError(path, pointer(*fields), message, "invalid-setting")
    return data
