#!/usr/bin/env bash
# #775: build each probe for wasm32 (release, the browser deck's profile) and print the bytes after wasm-bindgen,
# gzip -9 and brotli -11 (and after wasm-opt -Os when it is on PATH). Take the heavy lock first (LINES.md).
# Usage: CARGO_TARGET_DIR=<outside the repo> ./measure.sh [probe ...]
set -euo pipefail
cd "$(dirname "$0")"
TARGET="${CARGO_TARGET_DIR:-target}"
OUT="${OUT:-$TARGET/bindgen}"
probes=("$@")
[ ${#probes[@]} -eq 0 ] && probes=(p0-base p1-egui-text p2-egui-edit p3-parley p4-cosmic p5-gpu p6-glyphon p7-hybrid)
printf '%-14s %10s %10s %10s %10s\n' probe wasm gzip brotli wasm-opt
for p in "${probes[@]}"; do
	RUSTC_WRAPPER= cargo build --quiet --release --target wasm32-unknown-unknown -p "$p"
	n="${p//-/_}"
	wasm-bindgen --target web --no-typescript --out-dir "$OUT/$p" "$TARGET/wasm32-unknown-unknown/release/$n.wasm"
	f="$OUT/$p/${n}_bg.wasm"
	sizes=$(node -e "const z=require('zlib'),b=require('fs').readFileSync(process.argv[1]);console.log(b.length,z.gzipSync(b,{level:9}).length,z.brotliCompressSync(b,{params:{[z.constants.BROTLI_PARAM_QUALITY]:11}}).length)" "$f")
	opt=-
	if command -v wasm-opt >/dev/null; then wasm-opt -Os --enable-bulk-memory --enable-nontrapping-float-to-int "$f" -o "$f.opt" && opt=$(stat -c %s "$f.opt"); fi
	read -r w g b <<<"$sizes"
	printf '%-14s %10s %10s %10s %10s\n' "$p" "$w" "$g" "$b" "$opt"
done
