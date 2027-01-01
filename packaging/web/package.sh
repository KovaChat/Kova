#!/bin/bash
# Builds the web version and packs it into dist.
set -euo pipefail
cd "$(dirname "$0")/../.."
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
web/build.sh
mkdir -p dist
tar -czf "dist/kova-$version-web.tar.gz" -C target/web .
