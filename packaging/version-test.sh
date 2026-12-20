#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
manifest=$(mktemp)
folder=$(mktemp -d)
trap 'rm -r "$manifest" "$folder"' EXIT

result() {
    echo "version = \"${1#v}\"" > "$manifest"
    ./version.sh "$1" "$manifest" 2>/dev/null || echo refused
}

expect() {
    local wanted=$1 tag
    shift
    for tag in "$@"; do
        if [ "$(result "$tag")" != "$wanted" ]; then
            echo "$tag: expected $wanted, got $(result "$tag")" >&2
            exit 1
        fi
    done
}

expect prerelease=false v0.0.1 v1.2.3 v10.20.30
expect prerelease=true v1.0.0-rc1 v1.0.0-alpha v1.0.0-beta.1 v1.0.0-0.3.7 v1.0.0-x-y-z.4 v1.0.0-0a
expect refused v1 v1.2 v1.2.3.4 v01.2.3 v1.02.3 v1.0.0-01 v1.0.0- v1.0.0-a..b 1.2.3 v1.2.3+5 v1.2.3-ä vnext
echo 'version = "2.0.0"' > "$manifest"
if ./version.sh v1.0.0 "$manifest" 2>/dev/null; then
    echo "a tag that differs from Cargo.toml was accepted" >&2
    exit 1
fi
for versions in "1.0.0-rc.2 1.0.0-rc.2.dev.7" "1.2.9 1.2.10-dev.7"; do
    read -r version wanted <<< "$versions"
    printf '[workspace.package]\nversion = "%s"\n' "$version" > "$folder/Cargo.toml"
    printf 'name = "other"\nversion = "%s"\nname = "kova-core"\nversion = "%s"\n' "$version" "$version" > "$folder/Cargo.lock"
    ./dev-version.sh 7 "$folder" > /dev/null
    if ! grep -q "^version = \"$wanted\"$" "$folder/Cargo.toml" ||
        [ "$(tail -1 "$folder/Cargo.lock")" != "version = \"$wanted\"" ] ||
        [ "$(sed -n 2p "$folder/Cargo.lock")" != "version = \"$version\"" ]; then
        echo "the dev version of $version is wrong" >&2
        exit 1
    fi
done
