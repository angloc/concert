"""Run and compare a captured I30 fixture in native Rust or a Chromium worker."""

import argparse
import json
import os
import shutil
import struct
import subprocess
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from tempfile import TemporaryDirectory
from threading import Event, Thread

from fixture_io import PCM, digest, write_json
from i30_room import INPUTS, check
from playwright.sync_api import sync_playwright

ASSETS = Path(__file__).resolve().parents[1] / "crates/room"
SAMPLE_RATE = 44_100


def prepare(fixture: Path, dest: Path) -> list[str]:
    """Pack the verified source channels and options once for both hosts."""
    manifest = json.loads((fixture / "room.json").read_text())
    if manifest["sample_rate_hz"] != SAMPLE_RATE:
        raise ValueError("The room experiment requires 44,100 Hz inputs")
    names = []
    for call in manifest["calls"]:
        processor = call["processor"]
        settings = call["settings"]
        if processor == "early":
            if not settings["skip_direct"]:
                raise ValueError("The experiment supports reflected paths only")
            kind = 0
            options = [
                *settings["src"],
                *settings["lis"],
                settings["absorb"],
                settings["order"],
                settings["tmax"],
                settings["pre"],
            ]
        else:
            kind = 1
            options = [
                settings[key]
                for key in ("t60", "t60hi", "fc", "predelay", "tail", "lowcut", "size")
            ]
        paths = []
        for key in INPUTS[processor]:
            item = call["inputs"][key]
            path = fixture / item["file"]
            if digest(path) != item["sha256"]:
                raise ValueError(f"Fixture input checksum mismatch in {path}")
            paths.append(path)
        frames, remaining = divmod(paths[0].stat().st_size, PCM.itemsize)
        if remaining or any(
            path.stat().st_size != frames * PCM.itemsize for path in paths
        ):
            raise ValueError("Invalid room input channel lengths")
        name = Path(call["output"]).name
        names.append(name)
        with (dest / name).open("wb") as packet:
            packet.write(struct.pack(f"<II{len(options)}d", kind, frames, *options))
            for path in paths:
                with path.open("rb") as channel:
                    shutil.copyfileobj(channel, packet)
    return names


def native(executable: Path, source: Path, output: Path, runs: int) -> dict:
    """Run the native host with the measurement scoped to its child process."""
    process = subprocess.run(
        [str(executable.resolve()), str(runs), str(source), str(output)],
        check=True,
        capture_output=True,
        text=True,
    )
    return json.loads(process.stdout)


def tree_rss(root: int) -> int:
    """Sum the Chromium process tree's resident memory in KiB on Linux."""
    processes = {}
    for stat in Path("/proc").glob("[0-9]*/stat"):
        try:
            fields = stat.read_text().rsplit(")", 1)[1].split()
        except OSError:
            continue
        processes[int(stat.parent.name)] = (int(fields[1]), int(fields[21]))
    active = [root]
    rss = 0
    while active:
        pid = active.pop()
        if pid in processes:
            rss += processes[pid][1]
            active.extend(child for child, item in processes.items() if item[0] == pid)
    return rss * os.sysconf("SC_PAGE_SIZE") // 1024


def browser(
    wasm: Path,
    source: Path,
    output: Path,
    names: list[str],
    runs: int,
    *,
    worker: Path = ASSETS / "worker.js",
) -> dict:
    """Serve fixture packets on loopback and drive a real Chromium worker."""
    files = {
        "/": (ASSETS / "index.html", "text/html"),
        "/page.js": (ASSETS / "page.js", "text/javascript"),
        "/worker.js": (worker, "text/javascript"),
        "/engine.wasm": (wasm, "application/wasm"),
    }
    files.update(
        {
            f"/request/{i}": (source / name, "application/octet-stream")
            for i, name in enumerate(names)
        }
    )
    destinations = {f"/output/{i}": output / name for i, name in enumerate(names)}

    class FixtureServer(BaseHTTPRequestHandler):
        def log_message(self, _format, *_args):
            pass

        def do_GET(self):
            if self.path == "/requests.json":
                data = json.dumps({"count": len(names)}).encode()
                self.send_response(200)
                self.send_header("Content-Type", "application/json")
                self.send_header("Content-Length", str(len(data)))
                self.end_headers()
                self.wfile.write(data)
                return
            if self.path not in files:
                self.send_error(404)
                return
            path, content_type = files[self.path]
            self.send_response(200)
            self.send_header("Content-Type", content_type)
            self.send_header("Content-Length", str(path.stat().st_size))
            self.end_headers()
            with path.open("rb") as data:
                shutil.copyfileobj(data, self.wfile)

        def do_POST(self):
            if self.path not in destinations:
                self.send_error(404)
                return
            data = self.rfile.read(int(self.headers["Content-Length"]))
            destinations[self.path].write_bytes(data)
            self.send_response(204)
            self.end_headers()

    with (
        ThreadingHTTPServer(("127.0.0.1", 0), FixtureServer) as server,
        sync_playwright() as playwright,
    ):
        server_thread = Thread(target=server.serve_forever, daemon=True)
        server_thread.start()
        try:
            with playwright.chromium.launch() as chrom:
                cdp = chrom.new_browser_cdp_session()
                processes = cdp.send("SystemInfo.getProcessInfo")["processInfo"]
                root = next(
                    info["id"] for info in processes if info["type"] == "browser"
                )
                peak = tree_rss(root)
                if not peak:
                    raise RuntimeError("Could not measure the Chromium process tree")
                done = Event()

                def sample_memory():
                    nonlocal peak
                    while not done.wait(0.01):
                        peak = max(peak, tree_rss(root))

                sampler = Thread(target=sample_memory)
                sampler.start()
                try:
                    page = chrom.new_page()
                    page.goto(f"http://127.0.0.1:{server.server_port}/")
                    page.evaluate("window.benchmarkReady")
                    button = page.locator("#probe").bounding_box()
                    page.evaluate(
                        "(runs) => { window.result = window.runBenchmark(runs); }", runs
                    )
                    page.wait_for_function(
                        "document.querySelector('#progress').value !== 'Preparing renderer'"
                    )
                    page.mouse.click(
                        button["x"] + button["width"] / 2,
                        button["y"] + button["height"] / 2,
                    )
                    measurements = page.evaluate("window.result")
                    measurements["chromium_version"] = chrom.version
                finally:
                    done.set()
                    sampler.join()
                measurements["chromium_peak_tree_rss_kib"] = peak
            return measurements
        finally:
            server.shutdown()
            server_thread.join()


def main() -> int:
    """Run one host on one fixture and check the resulting room output."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("host", choices=("native", "browser"))
    parser.add_argument("fixture", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("binary", type=Path)
    parser.add_argument("--runs", type=int, default=3)
    args = parser.parse_args()
    if args.runs < 1:
        parser.error("--runs must be positive")
    args.output.mkdir(parents=True)
    with TemporaryDirectory() as temporary:
        source = Path(temporary)
        names = prepare(args.fixture, source)
        if args.host == "native":
            measurements = native(args.binary, source, args.output, args.runs)
        else:
            measurements = browser(args.binary, source, args.output, names, args.runs)
    write_json(args.output / "timings.json", measurements)
    print(json.dumps(measurements, indent=2))
    responsive = args.host == "native" or (
        measurements["animation_frames_during_work"] > 0
        and measurements["trusted_clicks_during_work"] > 0
    )
    if not responsive:
        print("No animation frame or trusted click recorded during rendering")
    return int(not (check(args.fixture, args.output) and responsive))


if __name__ == "__main__":
    raise SystemExit(main())
