#!/usr/bin/env bash
# Builds the browser version into web/dist (serve that folder statically).
# Needs: rustup target add wasm32-unknown-unknown
set -euo pipefail
root="$(cd "$(dirname "$0")/.." && pwd)"
cd "$root"
cargo build --release -p realms-client --target wasm32-unknown-unknown
out=web/dist
rm -rf "$out" && mkdir -p "$out"
cp target/wasm32-unknown-unknown/release/ferrum-realms.wasm "$out/"
if command -v wasm-opt >/dev/null; then
    wasm-opt -Oz --enable-bulk-memory --enable-nontrapping-float-to-int \
        "$out/ferrum-realms.wasm" -o "$out/ferrum-realms.wasm"
fi
# The JS loader ships with the macroquad crate; take the one matching Cargo.lock.
mq_dir="$(cargo metadata --format-version 1 --locked \
    | python3 -c 'import json,sys; print(next(p["manifest_path"] for p in json.load(sys.stdin)["packages"] if p["name"]=="macroquad").rsplit("/",1)[0])')"
cp "$mq_dir/js/mq_js_bundle.js" "$out/"
cp web/index.html web/realms.js "$out/"
ls -l "$out"
