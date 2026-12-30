"""Compose self-contained HTML from templates and trusted local resources."""

import re
import sys
from pathlib import Path

from jinja2 import Environment, FileSystemLoader, StrictUndefined
from markupsafe import Markup

from concert_tools import ROOT


class OfflinePage:
    """An HTML build with inline resource helpers and a script size report."""

    def __init__(self, overrides: dict[str, str] | None = None):
        self._root = Path(ROOT)
        self._overrides = overrides or {}
        self.scripts: list[tuple[str, int]] = []
        self.tags: list[str] = []
        self.missing: list[str] = []
        self._env = Environment(
            loader=FileSystemLoader(self._root),
            autoescape=True,
            undefined=StrictUndefined,
            keep_trailing_newline=True,
        )

    def _style(self, path: str) -> Markup:
        source = (self._root / path).read_text(encoding="utf-8")
        if re.search(r"</style", source, re.IGNORECASE):
            raise ValueError(f"{path} contains an HTML style terminator")
        return Markup(f"<style>\n{source}</style>")

    def _script(
        self, *paths: str, module: bool = False, optional: bool = False
    ) -> Markup:
        parts = []
        for path in paths:
            try:
                source = self._overrides.get(path)
                if source is None:
                    source = (self._root / path).read_text(encoding="utf-8")
            except FileNotFoundError:
                if not optional:
                    raise
                self.missing.append(path)
                continue
            source = re.sub(r"</(script)", r"<\\/\1", source, flags=re.IGNORECASE)
            source = source.replace("<!--", "<\\!--")
            self.scripts.append((path, len(source.encode())))
            parts.append(f"/* {path} */\n{source}")
        if not parts:
            return Markup()
        kind = ' type="module"' if module else ""
        tag = f"<script{kind}>\n" + "\n".join(parts) + "\n</script>"
        self.tags.append(tag)
        return Markup(tag)

    def write(self, template: str, output: Path, **context: object) -> bytes:
        """Render a complete page, write it atomically and return the written bytes."""
        html = self._env.get_template(template).render(
            stylesheet=self._style, script=self._script, **context
        )
        for url in re.findall(
            r"""(?:src|href)\s*=\s*["']((?:https?:)?//[^"']+)""", html
        ):
            print("warning: external reference in page:", url, file=sys.stderr)
        data = html.encode()
        output.parent.mkdir(parents=True, exist_ok=True)
        tmp = output.with_name(output.name + ".part")
        tmp.write_bytes(data)
        tmp.replace(output)
        return data
