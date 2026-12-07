#!/usr/bin/env bash
# #1134 scoped validation: clippy for touched crates (ui-timing on/off, native and wasm32), then the ticket's npm checks. Run under the heavy lock.
set -euo pipefail
while [ "$(node -p 'require("node:os").freemem()')" -lt 8589934592 ]; do sleep 20; done
root=$(cd "$(dirname "$0")/../../../.." && pwd)
export CARGO_TARGET_DIR='C:/Development/scutoons/.git/deck-target/scutoons-devin'
export RUSTC_WRAPPER=
checks="$root/agents/research/text-engine/egui-cost/check-results"
mkdir -p "$checks"
check_rc=0
run_check() {
	name=$1
	shift
	echo "== $name"
	if "$@" >"$checks/$name.log" 2>&1; then
		echo "$name ok"
	else
		rc=$?
		echo "$name failed rc=$rc (see check-results/$name.log)" >&2
		check_rc=1
	fi
}
cd "$root/deck"
run_check build-wasm-spores-ui-timing cargo build --locked --profile wasm-web --target wasm32-unknown-unknown -p spores-web --features ui-timing
run_check bindgen-spores wasm-bindgen --target web --no-typescript --out-dir "$root/agents/research/text-engine/egui-cost/pkg-spores" "$CARGO_TARGET_DIR/wasm32-unknown-unknown/wasm-web/spores_web.wasm"

cd "$root"
run_check browser-measure node agents/research/text-engine/egui-cost/drive.mjs

cd "$root/deck"
run_check clippy-native-ui-timing cargo clippy --locked -p deck-editor --features ui-timing --all-targets -- -D warnings
run_check clippy-native-default cargo clippy --locked -p deck-editor --all-targets -- -D warnings
run_check clippy-wasm-spores-ui-timing cargo clippy --locked --target wasm32-unknown-unknown -p spores-web --features ui-timing --all-targets -- -D warnings
run_check clippy-wasm-spores-default cargo clippy --locked --target wasm32-unknown-unknown -p spores-web --all-targets -- -D warnings
cd "$root/agents/research/text-engine/proto"
run_check clippy-wasm-text-proto-ui-timing cargo clippy --locked --target wasm32-unknown-unknown --features ui-timing --all-targets -- -D warnings
run_check clippy-wasm-text-proto-default cargo clippy --locked --target wasm32-unknown-unknown --all-targets -- -D warnings

cd "$root"
run_check check-core-only npm run check:core-only
run_check npm-check npm run check

echo "validation rc=$check_rc"
exit "$check_rc"
