"""Capture the actual deck-editor Spores host with its private file draft (#929).
Run: python scripts/capture-spores-editor.py PATH_TO_DECK_EDITOR OUTPUT_DIRECTORY
"""
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import tomllib

ROOT = Path(__file__).resolve().parents[1]
BINARY, OUTPUT = map(lambda argument: Path(argument).resolve(), sys.argv[1:])
OUTPUT.mkdir(parents=True, exist_ok=True)
core = tomllib.loads((ROOT / "deck/native/rigs/catpope.toml").read_text(encoding="utf8"))


def instrument_links(document):
    instruments = {doc["id"]: doc for doc in core["instrument"]}
    instruments.update({doc["id"]: doc for doc in document.get("instrument", [])})
    return [(link["from"], link["to"]) for link in instruments["drone"]["link"]]


with tempfile.TemporaryDirectory(prefix="scutoons-spores-") as temp:
    cache = Path(temp)
    draft = cache / "edit.toml"
    env = {**os.environ, "DECK_API": "http://127.0.0.1:1", "DECK_CACHE": temp,
           "DECK_TOML": str(cache / "deck.toml")}

    def capture(name, gesture, full=True):
        args = [str(BINARY), "--rig", "catpope", "--tab", "Spores", "--size", "1280,720",
                "--draft", str(draft), "--volume", "0", "--gesture", gesture,
                "--frames", "75", "--screenshot", str(OUTPUT / (name + ".png"))]
        if full:
            args.extend(["--full", "inspector"])
        with (OUTPUT / (name + ".log")).open("w", encoding="utf8") as log:
            subprocess.run(args, env=env, stdout=log, stderr=subprocess.STDOUT, check=True, timeout=120)
        assert (OUTPUT / (name + ".png")).stat().st_size > 1000

    default = instrument_links({})
    view = "spore:drone/fifth.out,view:mix.in1"
    capture("deck-before", view)
    capture("deck-connect", "spore:drone/fifth.out,mix.in1")
    connected = instrument_links(tomllib.loads(draft.read_text()))
    assert len(connected) == len(default) + 1
    assert connected[:-1] == default and connected[-1][0] in ("fifth", "fifth.out") and connected[-1][1] == "mix.in1"
    capture("deck-reload-connected", view)
    capture("deck-cut", "spore:drone/fifth.out,cut:mix.in1")
    assert instrument_links(tomllib.loads(draft.read_text())) == default
    capture("deck-reload-cut", view)

    # Use the repository's character model in the isolated cache, like an offline rig.
    model = "characters/catpope/model.glb"
    mesh = cache / "portraits" / model
    mesh.parent.mkdir(parents=True)
    shutil.copyfile(ROOT / "creator/static/storyboard/models/catpope.glb", mesh)
    core["rig"]["body"] = {"model": model, "height": 3}
    base = cache / "drafts/character.catpope.base.json"
    base.parent.mkdir(exist_ok=True)
    base.write_text(json.dumps({"bundle": core, "version": 1}), encoding="utf8")
    draft.unlink()
    capture("deck-pore-place", "pore:voice,voice.index", full=False)
    placed = tomllib.loads(draft.read_text())["rig"]["body"]["pores"]
    assert len(placed) == 1 and placed[0]["item"] == "voice.index"
    capture("deck-pore-reload", "pore:reload,voice.index", full=False)
    assert tomllib.loads(draft.read_text())["rig"]["body"]["pores"] == placed
    print("Verified native connect, cut, fresh-process reload and body pore", placed)
