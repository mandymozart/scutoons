#!/usr/bin/env bash
# #1134 release measuring builds. Run only while this worktree holds scripts/heavy-lock.mjs.
set -euo pipefail
while [ "$(node -p 'require("node:os").freemem()')" -lt 8589934592 ]; do sleep 20; done
root=$(cd "$(dirname "$0")/../../../.." && pwd)
# Malgun Gothic is Windows' Korean face and is not redistributable; copy it locally for the harness.
mkdir -p "$root/agents/research/text-engine/egui-cost/local"
if [ ! -s "$root/agents/research/text-engine/egui-cost/local/korean.ttf" ] && [ -s /c/Windows/Fonts/malgun.ttf ]; then
	cp /c/Windows/Fonts/malgun.ttf "$root/agents/research/text-engine/egui-cost/local/korean.ttf"
fi
export CARGO_TARGET_DIR='C:/Development/scutoons/.git/deck-target/scutoons-devin'
export RUSTC_WRAPPER=
cd "$root/deck"
cargo check -p deck-editor --features ui-timing
cargo build --release -p deck-editor --features ui-timing
cargo build --profile wasm-web --target wasm32-unknown-unknown -p spores-web --features ui-timing
wasm-bindgen --target web --no-typescript --out-dir "$root/agents/research/text-engine/egui-cost/pkg-spores" "$CARGO_TARGET_DIR/wasm32-unknown-unknown/wasm-web/spores_web.wasm"
cd "$root/agents/research/text-engine/proto"
cargo check --target wasm32-unknown-unknown --features ui-timing
cargo build --release --target wasm32-unknown-unknown --features ui-timing
wasm-bindgen --target web --no-typescript --out-dir "$root/agents/research/text-engine/egui-cost/pkg-text" "$CARGO_TARGET_DIR/wasm32-unknown-unknown/release/text_proto.wasm"
echo "builds done"
cd "$root"
measure_rc=0
if bash agents/research/text-engine/egui-cost/run-native.sh "$CARGO_TARGET_DIR/release/deck-editor.exe"; then
	echo "native measurements done"
else
	measure_rc=1
	echo "native measurements failed" >&2
fi
if node agents/research/text-engine/egui-cost/drive.mjs; then
	echo "browser measurements done"
else
	measure_rc=1
	echo "browser measurements failed" >&2
fi
echo "measurements done"
check_rc=0
if bash agents/research/text-engine/egui-cost/check-clippy.sh; then
	echo "checks done"
else
	check_rc=1
	echo "checks failed (see check-results/)" >&2
fi
if [ "$measure_rc" -eq 0 ] && [ "$check_rc" -eq 0 ]; then
	exit 0
fi
exit 1
