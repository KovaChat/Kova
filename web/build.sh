#!/usr/bin/env bash
# Builds the web version into target/web. Takes the cargo profile, release without one.
set -euo pipefail
cd "$(dirname "$0")/.."

profile=${1:-release}
directory=$([ "$profile" = dev ] && echo debug || echo "$profile")
out=target/web
wanted=$(sed -n 's/^wasm-bindgen = "\(.*\)"$/\1/p' Cargo.toml)

if [ "$(wasm-bindgen --version 2>/dev/null)" != "wasm-bindgen $wanted" ]; then
  echo "Install the matching wasm-bindgen: cargo install wasm-bindgen-cli --locked --version $wanted" >&2
  exit 1
fi

cargo build --locked --profile "$profile" --target wasm32-unknown-unknown -p kova-desktop
bun install --cwd web --frozen-lockfile --ignore-scripts

rm -rf "$out"
mkdir -p "$out"
wasm-bindgen --target web --no-typescript --out-dir "$out" \
  "target/wasm32-unknown-unknown/$directory/kova.wasm"
cp web/*.html web/*.css web/*.png web/kova.webmanifest web/start.js web/login.js web/recorder.js "$out"
cp assets/kova-icon.svg "$out/kova.svg"
cp web/node_modules/livekit-client/dist/livekit-client.{esm,e2ee.worker}.mjs "$out"

# The page shows how much of this is loaded.
sed -i.bak "s/max=\"1\"/max=\"$(wc -c < "$out/kova_bg.wasm" | tr -d ' ')\"/" "$out/index.html"
rm "$out/index.html.bak"

# An open page compares this with the one on the server to find a new version.
version=$(sed -n 's/^version = "\(.*\)"$/\1/p' Cargo.toml | head -n 1)
hash=$(cd "$out" && find . -type f -print0 | LC_ALL=C sort -z | xargs -0 sha256sum | sha256sum | cut -c 1-7)
sed -i.bak "s/name=\"kova-build\" content=\"\"/name=\"kova-build\" content=\"$version ($hash)\"/" "$out/index.html"
rm "$out/index.html.bak"
echo "Built $out"
