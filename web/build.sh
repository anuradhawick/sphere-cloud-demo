#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "$0")/.."
cargo build --locked --release --target wasm32-unknown-unknown --target-dir target -p pc-web

site_dir=target/web-site
mkdir -p "$site_dir"
cp web/site/{index.html,style.css,main.js,renderer.js} "$site_dir/"
cp cloud-core/src/shader.wgsl "$site_dir/"
cp target/wasm32-unknown-unknown/release/pc_web.wasm "$site_dir/"
