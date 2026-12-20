#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/../.."
binary=${1:-target/release/kova}
output=${2:-dist}
gstreamer=${GSTREAMER_ROOT:-/Library/Frameworks/GStreamer.framework/Versions/1.0}
architecture=$(uname -m)
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
app=$output/Kova.app
libraries=$app/Contents/Frameworks
plugins=$libraries/gstreamer

rm -rf "$app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources" "$plugins"
cp "$binary" "$app/Contents/MacOS/kova"
cp assets/kova.icns "$app/Contents/Resources/kova.icns"
sed -e "s/@VERSION@/${version%%-*}/g" -e "s/@MINIMUM@/${MACOSX_DEPLOYMENT_TARGET:-13.0}/g" \
    packaging/macos/Info.plist > "$app/Contents/Info.plist"

while read -r plugin; do
    file=$gstreamer/lib/gstreamer-1.0/libgst$plugin.dylib
    if [ ! -f "$file" ]; then
        echo "skipping $plugin, this GStreamer does not have it"
        continue
    fi
    lipo "$file" -thin "$architecture" -output "$plugins/libgst$plugin.dylib" 2>/dev/null \
        || cp "$file" "$plugins/"
done < packaging/gstreamer-plugins.txt

dependencies() {
    otool -L "$1" | tail -n +2 | awk '{print $1}' \
        | grep -E '^(@rpath/|/Library/Frameworks/GStreamer)' || true
}

bundle() {
    local file=$1 prefix=$2 dependency name
    for dependency in $(dependencies "$file"); do
        name=$(basename "$dependency")
        if [ "$name" = "$(basename "$file")" ]; then
            continue
        fi
        if [ ! -f "$libraries/$name" ]; then
            lipo "$gstreamer/lib/$name" -thin "$architecture" -output "$libraries/$name" 2>/dev/null \
                || cp "$gstreamer/lib/$name" "$libraries/$name"
            chmod u+w "$libraries/$name"
            install_name_tool -id "@rpath/$name" "$libraries/$name"
            bundle "$libraries/$name" "@loader_path"
        fi
        install_name_tool -change "$dependency" "$prefix/$name" "$file"
    done
}

chmod -R u+w "$app"
bundle "$app/Contents/MacOS/kova" "@executable_path/../Frameworks"
for plugin in "$plugins"/*.dylib; do
    install_name_tool -id "@rpath/$(basename "$plugin")" "$plugin"
    bundle "$plugin" "@loader_path/.."
done

check() {
    local file=$1 dependency path
    for dependency in $(otool -L "$file" | tail -n +2 | awk '{print $1}'); do
        case $dependency in
            /usr/lib/* | /System/*) continue ;;
            @executable_path/*) path=$app/Contents/MacOS/${dependency#@executable_path/} ;;
            @loader_path/*) path=$(dirname "$file")/${dependency#@loader_path/} ;;
            "@rpath/$(basename "$file")") continue ;;
            *) path= ;;
        esac
        if [ -z "$path" ] || [ ! -f "$path" ]; then
            echo "$file needs $dependency, which is not in the bundle" >&2
            return 1
        fi
    done
}

for file in "$app/Contents/MacOS/kova" "$libraries"/*.dylib "$plugins"/*.dylib; do
    check "$file"
done

find "$libraries" -name '*.dylib' -exec codesign --force --sign - {} +
codesign --force --sign - "$app"
codesign --verify --deep --strict "$app"
rm -rf "$output/disk"
mkdir "$output/disk"
cp -R "$app" "$output/disk/"
ln -s /Applications "$output/disk/Applications"
image=$output/kova-$version-macos-$architecture.dmg
for attempt in 1 2 3; do
    if hdiutil create -quiet -volname Kova -srcfolder "$output/disk" -ov -format UDZO "$image"; then
        break
    fi
    echo "hdiutil failed, attempt $attempt" >&2
    sleep 5
done
[ -f "$image" ]
rm -rf "$output/disk"
