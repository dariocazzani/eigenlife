#!/bin/sh
# Build the engine for the web page in site/
set -e
cd "$(dirname "$0")/.."
[ ! -d .rustup ] || . ./env.sh
cargo build -p eigenlife-wasm --release --target wasm32-unknown-unknown
wasm-bindgen target/wasm32-unknown-unknown/release/eigenlife_wasm.wasm \
  --target web --no-typescript --out-dir site/pkg
echo "ready. Serve it with: python3 -m http.server -d site 8080"
