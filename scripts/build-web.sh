#!/bin/sh
# Build the browser demo and emit site/ for github.io.
set -e
cd "$(dirname "$0")/.."
[ ! -d .rustup ] || . ./env.sh
cargo build -p eigenlife-web --release --target wasm32-unknown-unknown
wasm-bindgen target/wasm32-unknown-unknown/release/eigenlife-web.wasm \
  --target web --out-dir site
echo "site/ ready — serve with: python3 -m http.server -d site 8080"
