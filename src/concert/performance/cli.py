"""Check, plan, audition, render, remix and export an audio production."""

import argparse
import json
from pathlib import Path
from tempfile import TemporaryDirectory

from concert_tools import flac

from concert.performance import audition as listen
from concert.performance import check as checking
from concert.performance import remix, render
from concert.performance.production import Production
from concert.performance.resources import resource_roots


def main(argv: list[str] | None = None) -> None:
    """Expose the commands used in normal song production."""
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest="command", required=True)
    check = commands.add_parser("check", help="validate the complete cast and score")
    check.add_argument(
        "--json", action="store_true", help="write a versioned JSON report"
    )
    plan = commands.add_parser(
        "plan", help="resolve the complete cast without synthesis"
    )
    audition = commands.add_parser("audition", help="synthesise one vocal line")
    for command in (plan, audition):
        command.add_argument(
            "--prosody", type=Path, help="version 2 prosody editor export"
        )
        command.add_argument(
            "--from-render", type=Path, help="completed render with reusable inputs"
        )
    audition.add_argument("--line", type=int, help="one-based line number")
    audition.add_argument(
        "--from-plan", type=Path, help="unedited production plan for a single-line edit"
    )
    audition.add_argument("--performer", help="voice cast ID, default the lead")
    audition.add_argument("--out", type=Path, required=True)
    produce = commands.add_parser("render", help="plan, synthesise and mix")
    reuse = commands.add_parser("remix", help="apply mix edits to the existing stems")
    export = commands.add_parser(
        "export", help="encode the existing master as lossless FLAC"
    )
    for command in (check, plan, audition, produce):
        command.add_argument("production", type=Path)
        command.add_argument("--resource-path", type=Path, action="append", default=[])
    for command in (plan, audition, produce, reuse, export):
        command.add_argument("--build", type=Path, required=True)
    for command in (plan, audition, produce):
        command.add_argument("--fit", action="store_true")
        command.add_argument("--strict", action="store_true")
    export.add_argument("--out", type=Path, required=True)
    args = parser.parse_args(argv)

    try:
        if args.command == "check":
            if not checking.run(args.production, args.resource_path, as_json=args.json):
                parser.exit(1)
        elif args.command in {"plan", "audition"}:
            if (args.build / remix.MANIFEST).exists():
                raise ValueError(
                    "Use a separate --build directory for planning and auditions"
                )
            if args.from_render is not None:
                remix.load(args.from_render)
            production = Production.load(
                args.production, resource_paths=args.resource_path, check_inputs=True
            )
            if args.command == "plan":
                planned = render.build_plan(
                    args.production,
                    production,
                    args.build,
                    strict=args.strict,
                    fit=args.fit,
                    prosody=args.prosody,
                    editor_score=True,
                    fitted_from=args.from_render,
                )
                (args.build / "stage-timings.json").write_text(
                    json.dumps(planned.timings, indent=2) + "\n"
                )
                print(args.build / "resolved-plan.json")
            else:
                print(
                    json.dumps(
                        listen.run(
                            args.production,
                            production,
                            args.build,
                            args.out,
                            strict=args.strict,
                            fit=args.fit,
                            prosody=args.prosody,
                            line=args.line,
                            performer=args.performer,
                            from_render=args.from_render,
                            from_plan=args.from_plan,
                        )
                    )
                )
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
