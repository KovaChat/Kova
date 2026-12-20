#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/../.."
libraries=$(realpath -m "$1")
kotlin=$(realpath -m "$2")
profile=$3
shift 3
targets=()
for abi in "$@"; do
    targets+=(-t "$abi")
done
export ANDROID_HOME=${ANDROID_HOME:-$HOME/Android/Sdk}
export ANDROID_NDK_HOME=${ANDROID_NDK_HOME:-$(ls -d "$ANDROID_HOME"/ndk/* | sort -V | tail -1)}
configuration=()
if [ -n "${KOVA_CARGO_CONFIG:-}" ]; then
    configuration=(--config "$KOVA_CARGO_CONFIG")
fi
rm -rf "$libraries"
mkdir -p "$libraries" "$libraries/../webrtc"
KOVA_WEBRTC_JAR=$(realpath "$libraries/..")/webrtc/libwebrtc.jar
export KOVA_WEBRTC_JAR
CARGO_PROFILE_RELEASE_STRIP=none cargo ndk "${targets[@]}" -P 29 -o "$libraries" build "${configuration[@]}" --locked -p kova-mobile --profile "$profile"
cargo run "${configuration[@]}" --locked -q -p kova-bindgen -- generate --library "$libraries/$1/libkova.so" \
    --language kotlin --no-format --out-dir "$kotlin"
if [ "$profile" = release ]; then
    "$ANDROID_NDK_HOME"/toolchains/llvm/prebuilt/*/bin/llvm-strip --strip-unneeded "$libraries"/*/libkova.so
fi
