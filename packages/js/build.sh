#!/usr/bin/env bash
# Builds the WebAssembly binaries of the npm package, one per entry point
# and one that draws SVG where there is no canvas, then compiles the
# TypeScript wrappers into dist/.
set -euo pipefail
cd "$(dirname "$0")"
root="$(cd ../.. && pwd)"
target_dir="${CARGO_TARGET_DIR:-$root/target}"

# The CLI and the Rust library must agree about the wasm-bindgen ABI.
version="$(awk '/^name = "wasm-bindgen"$/{getline; gsub(/"/, "", $3); print $3}' "$root/Cargo.lock")"
cli="${WASM_BINDGEN:-wasm-bindgen}"
if [[ "$("$cli" --version 2>/dev/null || true)" != "wasm-bindgen $version" ]]; then
  cli="$target_dir/bindgen-cli/bin/wasm-bindgen"
  if [[ "$("$cli" --version 2>/dev/null || true)" != "wasm-bindgen $version" ]]; then
    cargo install --locked --version "$version" --root "$target_dir/bindgen-cli" wasm-bindgen-cli
  fi
fi

rustup target add wasm32-unknown-unknown
rm -rf dist
mkdir -p dist/wasm

build() {
  RUSTFLAGS="${RUSTFLAGS:-} -C target-feature=+simd128" cargo build --locked --release \
    --target wasm32-unknown-unknown -p open-qr-wasm --features "$1"
  cp "$target_dir/wasm32-unknown-unknown/release/open_qr_wasm.wasm" "$target_dir/open_qr_$1.wasm"
}

optimize() {
  if command -v wasm-opt >/dev/null 2>&1; then
    wasm-opt -O3 --enable-simd --enable-bulk-memory --enable-nontrapping-float-to-int \
      --enable-sign-ext --enable-mutable-globals --enable-reference-types --enable-multivalue \
      --strip-debug --strip-producers "$1" -o "$1"
  fi
}

build generate
"$cli" --target web --out-dir dist/wasm --out-name open_qr_generate "$target_dir/open_qr_generate.wasm"
optimize dist/wasm/open_qr_generate_bg.wasm

build raster
"$cli" --target web --out-dir dist/wasm --out-name open_qr_raster "$target_dir/open_qr_raster.wasm"
optimize dist/wasm/open_qr_raster_bg.wasm

build scan
bindings="$target_dir/open-qr-scan-bindings"
"$cli" --target no-modules --no-typescript --out-dir "$bindings" --out-name open_qr_scan "$target_dir/open_qr_scan.wasm"
# Each call owns its module, memory and models, so several scanners can run
# side by side, for example one per worker.
{
  echo 'export async function createScanner(source) {'
  cat "$bindings/open_qr_scan.js"
  echo 'await wasm_bindgen({ module_or_path: source });'
  echo 'return new wasm_bindgen.BrowserScanner();'
  echo '}'
} > dist/wasm/open_qr_scan.js
cp "$bindings/open_qr_scan_bg.wasm" dist/wasm/open_qr_scan_bg.wasm
optimize dist/wasm/open_qr_scan_bg.wasm
cp src/wasm/open_qr_scan.d.ts dist/wasm/open_qr_scan.d.ts

npx tsc
cp ../../LICENSE ../../NOTICE .
