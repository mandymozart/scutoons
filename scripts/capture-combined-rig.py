"""Capture the D9 shot set of the combined rig (#1226 U10), one network in three views and two themes.

The deck editor opens the combined rig (`item.drum-machine`: the crows rave's drum machine carrying the head and D9's
parts) on a check run's catalog built from the deck's own rig TOMLs, with the great bell selected (`--select
part:bottom`), and saves six 1280x720 shots:

    combined-rig-scene-{night,day}.png    the stage, the tree closed: the rig in the scene (the inspector is essential,
                                          so it stays, showing the selected great bell)
    combined-rig-tree-{night,day}.png     the Rigging tree, the stage and the PART inspector of the great bell
    combined-rig-canvas-{night,day}.png   the Spores canvas, the inspector full: the carrier, its parts as cards and
                                          the carrier's routes into them

Every shot is asserted: the editor exited 0, the frame is 1280x720, the file is larger than 1000 bytes, and the run's
`peaks=` line has a drum voice above 0.01, so the carrier is heard as well as drawn. The editor's gate line is printed
with the peaks.

Run: python scripts/capture-combined-rig.py PATH_TO_DECK_EDITOR OUTPUT_DIRECTORY MODULES_DIRECTORY

MODULES_DIRECTORY is the wasm32 build of the analog and drumseq module kinds (`analog_module.wasm`,
`drumseq_module.wasm`); DECK_MODULES may name it instead of the third argument.
"""
import json
import os
import re
import subprocess
import sys
import tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
BINARY, OUTPUT = map(lambda argument: Path(argument).resolve(), sys.argv[1:3])
if len(sys.argv) > 3:
    MODULES = Path(sys.argv[3]).resolve()
elif os.environ.get("DECK_MODULES"):
    MODULES = Path(os.environ["DECK_MODULES"]).resolve()
else:
    sys.exit("pass MODULES_DIRECTORY (or DECK_MODULES) with the analog and drumseq wasm builds")
OUTPUT.mkdir(parents=True, exist_ok=True)
for name in ("analog_module.wasm", "drumseq_module.wasm"):
    if not (MODULES / name).is_file():
        sys.exit(f"{MODULES} has no {name}: build -p analog-module -p drumseq-module for wasm32")

# The catalog the server answers (`/catalog/docs/rigs|instruments|presets` as `<kind>.json`), from the deck's own rigs.
rigs, instruments, presets = [], [], []
seen_instruments, seen_presets = set(), set()
for path in sorted((ROOT / "deck/native/rigs").glob("*.toml")):
    doc = tomllib.loads(path.read_text(encoding="utf8"))
    rig = doc.get("rig")
    if rig and rig.get("subject"):
        rigs.append({"id": rig["subject"], "latest": 1, "toons": ["*"], "content": rig})
    for instrument in doc.get("instrument", []):
        if instrument["id"] not in seen_instruments:
            seen_instruments.add(instrument["id"])
            instruments.append({"id": instrument["id"], "latest": 1, "content": instrument})
    for preset in doc.get("preset", []):
        if preset["id"] not in seen_presets:
            seen_presets.add(preset["id"])
            presets.append({"id": preset["id"], "latest": 1, "content": preset})

cache, catalog = OUTPUT / "cache", OUTPUT / "catalog"
(cache / "drafts").mkdir(parents=True, exist_ok=True)
catalog.mkdir(exist_ok=True)


def entries(path, rows):
    path.write_text(json.dumps({"entries": rows}), encoding="utf8")


entries(catalog / "rigs.json", rigs)
entries(catalog / "instruments.json", instruments)
entries(catalog / "presets.json", presets)
entries(catalog / "modules.json", [])

# The editor's check run reads the rig's base bundle from cache/drafts/<subject>.base.json.
combined = tomllib.loads((ROOT / "deck/native/rigs/drum_machine.toml").read_text(encoding="utf8"))
base = {"version": 1, "bundle": {"rig": combined["rig"], "instrument": combined["instrument"], "preset": combined.get("preset", [])}}
(cache / "drafts/item.drum-machine.base.json").write_text(json.dumps(base), encoding="utf8")
(cache / "deck.toml").write_text("", encoding="utf8")

env = {
    **os.environ,
    "DECK_API": "http://127.0.0.1:1",
    "DECK_CACHE": str(cache),
    "DECK_TOML": str(cache / "deck.toml"),
    "DECK_MODULES": str(MODULES),
}

# The three views of D9; every shot selects the great bell (`--select part:bottom`), closes the panels that do not
# belong to the view, and uses the one size and frame count the set is fixed at.
VIEWS = {
    "scene": ["--close", "tree,library,inspector,audio,info,mixer,dop"],
    "tree": ["--close", "library,audio,info,mixer,dop"],
    "canvas": ["--tab", "Spores", "--full", "inspector", "--close", "library,audio,info,mixer,dop"],
}
SIZE, FRAMES = (1280, 720), 75


def ihdr(path):
    """The PNG's width and height, from its IHDR chunk (no image library)."""
    data = path.read_bytes()[:24]
    if data[:8] != b"\x89PNG\r\n\x1a\n":
        raise ValueError(f"{path} is not a PNG")
    return int.from_bytes(data[16:20], "big"), int.from_bytes(data[20:24], "big")


def gate(log):
    """The editor's gate line: frames, size and peaks from the last line."""
    line = next((line for line in reversed(log.read_text(encoding="utf8", errors="replace").splitlines()) if "deck-editor:" in line), "")
    frames = re.search(r"frames=(\d+)", line)
    size = re.search(r"size=(\d+)x(\d+)", line)
    peaks = re.search(r"peaks=([^ ]+)", line)
    return line, int(frames.group(1)) if frames else None, tuple(map(int, size.groups())) if size else None, peaks.group(1) if peaks else None

shots = []
for theme in ("night", "day"):
    for view, extra in VIEWS.items():
        name = f"combined-rig-{view}-{theme}"
        shot, log = OUTPUT / f"{name}.png", OUTPUT / f"{name}.log"
        args = [str(BINARY), "--rig", "item.drum-machine", "--catalog", str(catalog),
                "--size", f"{SIZE[0]},{SIZE[1]}", "--theme", theme, "--frames", str(FRAMES),
                "--select", "part:bottom", "--volume", "0", "--screenshot", str(shot)] + extra
        with log.open("w", encoding="utf8") as handle:
            done = subprocess.run(args, env=env, stdout=handle, stderr=subprocess.STDOUT, timeout=180)
        if done.returncode != 0:
            sys.exit(f"{name}: editor exit {done.returncode}\n" + log.read_text(encoding="utf8", errors="replace")[-3000:])
        if not shot.is_file() or shot.stat().st_size <= 1000:
            sys.exit(f"{name}: no shot larger than 1000 bytes at {shot}")
        width, height = ihdr(shot)
        if (width, height) != SIZE:
            sys.exit(f"{name}: {width}x{height}, not {SIZE[0]}x{SIZE[1]}")
        line, frames, size, peaks = gate(log)
        if frames != FRAMES or size != SIZE:
            sys.exit(f"{name}: the gate line says frames={frames} size={size}, not {FRAMES}/{SIZE}\n{line}")
        heard = {voice: float(level) for voice, level in (pair.split(":") for pair in (peaks or "").split(",") if ":" in pair)}
        if not any(level > 0.01 for level in heard.values()):
            sys.exit(f"{name}: no voice above 0.01 in peaks={peaks}\n{line}")
        shots.append({"name": name, "bytes": shot.stat().st_size, "size": f"{width}x{height}",
                      "frames": frames, "peaks": peaks})

print(json.dumps({"rigs": len(rigs), "instruments": len(instruments), "presets": len(presets), "shots": shots}, indent=2))
