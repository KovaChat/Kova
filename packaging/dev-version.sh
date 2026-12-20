#!/bin/bash
set -euo pipefail
export LC_ALL=C
build=$1
root=${2:-$(dirname "$0")/..}
version=$(sed -n 's/^version = "\(.*\)"/\1/p' "$root/Cargo.toml" | head -1)
if [[ $version == *-* ]]; then
    dev=$version.dev.$build
else
    dev=${version%.*}.$((${version##*.} + 1))-dev.$build
fi
sed -i.old "s/^version = \"$version\"/version = \"$dev\"/" "$root/Cargo.toml"
awk -v old="version = \"$version\"" -v new="version = \"$dev\"" '
    /^name = / { own = /^name = "kova-/ }
    own && $0 == old { $0 = new }
    { print }
' "$root/Cargo.lock" > "$root/Cargo.lock.new"
mv "$root/Cargo.lock.new" "$root/Cargo.lock"
rm "$root/Cargo.toml.old"
echo "$dev"
