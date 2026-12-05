"""Driver command: python scripts/check-event-spores.py DECK_EDITOR CHROME WASM_ASSET_DIR LIVE_CORE_WASM [SHOT_DIR]."""
import argparse
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import tomllib

ROOT = Path(__file__).resolve().parents[1]
def native_fixture(phase):
    fixture = json.loads((ROOT / "deck/live-core/tests/fixtures/canvas-lifecycle.json").read_bytes())
    listener = next(n for n in fixture["instrument"][1]["node"] if n.get("source") == "canvas")
    listener["listen"] = ["canvas." + phase]

    def value(item):
        if isinstance(item, dict):
            return "{ " + ", ".join(json.dumps(k) + " = " + value(v) for k, v in item.items()) + " }"
        if isinstance(item, list):
            return "[" + ", ".join(map(value, item)) + "]"
        return json.dumps(item, allow_nan=False)

    text = "\n".join(f"{k} = {value(v)}" for k, v in fixture.items())
    assert tomllib.loads(text) == fixture
    return text


if sys.argv[1:] == ["--fixture-preflight"]:
    for phase in ("started", "refused"):
        native_fixture(phase)
    print("Both native TOML fixtures round-trip to the browser's JSON fixture.")
    sys.exit(0)

parser = argparse.ArgumentParser(description=__doc__)
for name in ("editor", "chrome", "assets", "engine"):
    parser.add_argument(name, type=Path)
parser.add_argument("shots", type=Path, nargs="?", default=Path("scutoons-shots/1151-event-spores"))
args = parser.parse_args()
shots = args.shots.resolve()
shots.mkdir(parents=True, exist_ok=True)
editor, chrome, assets, engine = (p.resolve(strict=True) for p in (args.editor, args.chrome, args.assets, args.engine))

with tempfile.TemporaryDirectory(prefix="scutoons-1151-") as temp:
    draft = Path(temp) / "draft.toml"
    env = dict(os.environ, DECK_API="http://127.0.0.1:1", DECK_CACHE=temp, DECK_TOML=str(Path(temp) / "deck.toml"))

    def capture(name, gesture, frames=64):
        image = shots / (name + ".png")
        with tempfile.TemporaryDirectory(dir=shots) as run:
            fresh = Path(run) / image.name
            done = subprocess.run([editor, "--rig", "catpope", "--wire", "--locale", "en", "--tab", "Spores", "--full", "inspector",
                                   "--size", "1280,720", "--draft", draft, "--volume", "0", "--frames", str(frames),
                                   "--gesture", gesture, "--screenshot", fresh], env=env, cwd=ROOT, timeout=120,
                                  stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
            (shots / (name + ".log")).write_bytes(done.stdout)
            done.check_returncode()
            assert fresh.read_bytes().startswith(bytes.fromhex("89504e470d0a1a0a"))
            fresh.replace(image)
            return done.stdout

    capture("native-right-click", "event:drone,menu")
    capture("native-scopes", "event:drone,@scopes")
    assert (shots / "native-scopes.png").read_bytes() != (shots / "native-right-click.png").read_bytes(), "The event scope picker must change the full Inspector frame"
    capture("native-hand", "event:drone,event:hand")
    capture("native-patch", "event:drone,events")
    before = draft.read_bytes()
    assert b"event-spore refused=disconnected draft=unchanged" in capture("native-refused", "event:drone,refusal")
    assert draft.read_bytes() == before
    capture("native-connect", "spore:drone/hand.events,events.start")
    old = draft.read_bytes()
    inst = next(i for i in tomllib.loads(old.decode())["instrument"] if i["id"] == "drone")
    assert any(edge["from"] == "hand.events" and edge["to"] == "events.start" for edge in inst["link"])
    assert b"event-spore delivered=1 draft=unchanged" in capture("native-play", "event:drone,play")
    assert draft.read_bytes() == old
    for phase, card, response in [("started", "hand", "sounds"), ("refused", "hand2", "sounds"),
                                   ("started", "hand2", "silent"), ("refused", "hand", "silent")]:
        data = native_fixture(phase)
        draft.write_bytes(data.encode("utf-8"))
        evidence = capture(f"native-{phase}-{card}", f"lifecycle:{card},{response}", frames=120)
        assert f"event-spore listener={response} peak=".encode() in evidence
        assert draft.read_bytes() == data.encode("utf-8")
    subprocess.run(["node", str(ROOT / "scripts/check-event-spores.mjs"), chrome, assets, engine, shots],
                   cwd=ROOT, check=True, timeout=150)
print("Native and wasm event-spore checks passed.", shots)
