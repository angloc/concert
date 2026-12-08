"""Check, render, remix and export an audio production."""

import argparse
import json
from pathlib import Path
from tempfile import TemporaryDirectory

from concert.mix import flac
from concert.performance import check as checking
from concert.performance import remix, render
from concert.performance.production import Production
from concert.performance.resources import resource_roots


def main(argv: list[str] | None = None) -> None:
    """Expose the four commands used in normal song production."""
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest="command", required=True)
    check = commands.add_parser("check", help="validate the complete cast and score")
    check.add_argument(
        "--json", action="store_true", help="write a versioned JSON report"
    )
    produce = commands.add_parser("render", help="plan, synthesise and mix")
    reuse = commands.add_parser("remix", help="apply mix edits to the existing stems")
    export = commands.add_parser(
        "export", help="encode the existing master as lossless FLAC"
    )
    for command in (check, produce):
        command.add_argument("production", type=Path)
        command.add_argument("--resource-path", type=Path, action="append", default=[])
    for command in (produce, reuse, export):
        command.add_argument("--build", type=Path, required=True)
    produce.add_argument("--fit", action="store_true")
    produce.add_argument("--strict", action="store_true")
    export.add_argument("--out", type=Path, required=True)
    args = parser.parse_args(argv)

    try:
        if args.command == "check":
            if not checking.run(args.production, args.resource_path, as_json=args.json):
                parser.exit(1)
        elif args.command == "render":
            production = Production.load(
                args.production, resource_paths=args.resource_path
            )
            print(
                json.dumps(
                    render.render(
                        args.production,
                        production,
                        args.build,
                        fit=args.fit,
                        strict=args.strict,
                        roots=resource_roots(args.resource_path),
                    )
                )
            )
        elif args.command == "remix":
            print(json.dumps(remix.run(args.build)))
        else:
            remix.load(args.build)
            master = args.build / "mix.wav"
            if (
                args.out.suffix.lower() != ".flac"
                or args.out.resolve() == master.resolve()
            ):
                raise ValueError("Export needs a separate .flac output path")
            args.out.parent.mkdir(parents=True, exist_ok=True)
            with TemporaryDirectory(
                prefix=".concert-export-", dir=args.out.parent
            ) as folder:
                output = Path(folder, "master.flac")
                print(flac.encode(str(master), str(output), lossy=False)[0])
                output.replace(args.out)
    except (OSError, ValueError, KeyError, StopIteration) as error:
        parser.exit(1, f"{error or 'Unable to resolve the written score'}\n")
