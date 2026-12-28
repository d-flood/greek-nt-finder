#!/bin/sh
set -eu
cd "$(dirname "$0")"
cargo build --locked --target wasm32-unknown-unknown --release
cp target/wasm32-unknown-unknown/release/greek_nt_finder.wasm ../web/finder.wasm
chmod 644 ../web/finder.wasm
