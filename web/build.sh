#!/usr/bin/env bash
# Build both demos for the web into dist/:
#   dist/          the dodecahedron
#   dist/sphere/   the sphere mirror
#
# Needs the wasm32-unknown-unknown target and wasm-bindgen-cli at the same
# version as the wasm-bindgen crate in Cargo.lock. wasm-opt (binaryen) is used
# if it is installed.
#
# Serve locally with e.g. `python3 -m http.server -d dist`.
set -euo pipefail
cd "$(dirname "$0")/.."

OUT=dist
TARGET=wasm32-unknown-unknown
rm -rf "$OUT"

# build <bin> <out dir> <title> <link to the other demo> <its label>
build() {
  local bin=$1 dir=$2 title=$3 other_href=$4 other_label=$5
  cargo build --profile web --target "$TARGET" --bin "$bin"
  mkdir -p "$dir"
  wasm-bindgen --no-typescript --target web --out-dir "$dir" --out-name "$bin" \
    "target/$TARGET/web/$bin.wasm"
  if command -v wasm-opt >/dev/null; then
    wasm-opt -Os --strip-debug \
      -o "$dir/${bin}_bg.wasm" "$dir/${bin}_bg.wasm"
  fi
  cp -r assets "$dir/"
  sed -e "s|{{BIN}}|$bin|g" -e "s|{{TITLE}}|$title|g" \
    -e "s|{{OTHER_HREF}}|$other_href|g" -e "s|{{OTHER_LABEL}}|$other_label|g" \
    web/index.html >"$dir/index.html"
}

build dodecahedron "$OUT" "Dodecahedron" "sphere/" "Sphere mirror"
build sphere "$OUT/sphere" "Sphere mirror" "../" "Dodecahedron"

# Each page only needs its own shader.
rm "$OUT/assets/shaders/sphere_mirror.wesl" "$OUT/sphere/assets/shaders/half_mirror.wesl"

echo "Built $OUT/"
