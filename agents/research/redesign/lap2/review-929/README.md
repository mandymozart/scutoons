# Spores lap 2 host evidence

The native sequence uses the Catpope core rig. Inside the drone track, compare the fifth oscillator and mix input 1. The second cable is added, survives a fresh editor process, and disappears after the cut. The first cable stays connected. The deck uses a private file draft and cache.

| Before | Connect | Reload connected | Cut | Reload cut |
| --- | --- | --- | --- | --- |
| [Before](deck-before.png) | [Connect](deck-connect.png) | [Reload](deck-reload-connected.png) | [Cut](deck-cut.png) | [Reload](deck-reload-cut.png) |

The body test Alt-clicks the voice index control and clicks a visible triangle on the Catpope mesh. A new process checks the saved pore and its painted hit area. [Placement](deck-pore-place.png) · [Reload](deck-pore-reload.png)

To repeat with Python 3.11 or later and a graphical session, build the deck editor, then run the capture script. Its first argument is the built executable and its second is a directory for PNGs and logs.

```sh
cargo build --manifest-path deck/Cargo.toml -p deck-editor
python scripts/capture-spores-editor.py PATH_TO_DECK_EDITOR OUTPUT_DIRECTORY
```

In Creator, both sequences use the rendered Spores canvas and the isolated local instrument draft. Each reload reopens the instrument at the saved version. The cut check also compares the other links in the draft.

| Action | Before | After | After reload |
| --- | --- | --- | --- |
| Connect | [Original](creator-before-cable.png) | [Connected](creator-after-cable.png) | [Connected after reload](creator-reloaded-cable.png) |
| Cut | [Original](creator-before-cut.png) | [Cut](creator-after-cut.png) | [Cut after reload](creator-reloaded-cut.png) |
