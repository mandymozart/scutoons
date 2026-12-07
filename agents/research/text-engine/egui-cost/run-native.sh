#!/usr/bin/env bash
# #1134 native runs. $1 is the release deck-editor binary built with --features ui-timing.
set -euo pipefail
exe=${1:?release deck-editor path}
out=$(dirname "$0")/native-results
mkdir -p "$out"
run() {
	local name=$1
	shift
	echo "== $name"
	if ! "$exe" --frames 720 --bench-warmup 120 --size 1280,800 "$@" 2>&1 | tee "$out/$name.log" | grep '^deck-editor:'; then
		echo "$name: no deck-editor summary" >&2
		return 1
	fi
}
run idle --demo far-nodes
run tree-2000-scroll --bench-ui tree --rig catpope
run playback-b1-b6-inspector --show agents/research/text-engine/egui-cost/b1-b6.show.json --workspace show --rigs deck/demos/rigs --book deck/demos/book.json --fire B1 --play --tab Inspector
