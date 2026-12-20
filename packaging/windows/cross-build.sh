#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/../.."
output=${1:-dist}
target_directory=${CARGO_TARGET_DIR:-$PWD/target}
tools=$target_directory/tools/windows
gstreamer=$tools/gstreamer
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
gstreamer_version=$(cat packaging/gstreamer-version.txt)
name=kova-$version-windows-x86_64
root=$output/$name

in_wine() (
    export WINEPREFIX=$tools/wine WINEDEBUG=-all WINEDLLOVERRIDES="winemenubuilder.exe=d;mscoree=d;mshtml=d;d3dcompiler_47=n"
    unset DISPLAY WAYLAND_DISPLAY
    "$@" >"$tools/wine.log" 2>&1
)

windows_path() {
    printf 'Z:%s' "$(realpath -m "$1" | tr / '\\')"
}

mkdir -p "$tools"
if [ ! -d "$tools/wine" ]; then
    in_wine wineboot -i
    in_wine wine reg add 'HKCU\Software\Wine\Drivers' /v Graphics /d null /f
fi
if [ ! -f "$gstreamer/version-$gstreamer_version" ]; then
    installer=gstreamer-1.0-msvc-x86_64-$gstreamer_version.exe
    url=https://gstreamer.freedesktop.org/data/pkg/windows/$gstreamer_version/msvc/$installer
    curl -fsSL --retry 3 -o "$tools/$installer" "$url"
    curl -fsSL --retry 3 "$url.sha256sum" | (cd "$tools" && sha256sum -c -)
    rm -rf "$gstreamer"
    in_wine wine "$tools/$installer" /VERYSILENT /SUPPRESSMSGBOXES /NORESTART /CURRENTUSER /TYPE=full "/DIR=$(windows_path "$gstreamer")"
    test -f "$gstreamer/lib/pkgconfig/gstreamer-1.0.pc"
    rm "$tools/$installer"
    touch "$gstreamer/version-$gstreamer_version"
fi
if [ ! -f "$tools/fxc.exe" ]; then
    python3 packaging/windows/toolchain.py "$tools"
    in_wine wine msiexec /a "$(windows_path "$tools/sdk/tools.msi")" /qn "TARGETDIR=$(windows_path "$tools/sdk/files")"
    compiler=$(find "$tools/sdk/files" -path '*/bin/*/x64/fxc.exe')
    cp "$(dirname "$compiler")/d3dcompiler_47.dll" "$compiler" "$tools/"
    rm -r "$tools/sdk"
fi

shaders=$tools/shaders
rm -rf "$shaders"
mkdir -p "$shaders"
source=$(cargo metadata --locked --format-version 1 | python3 -c '
import json, pathlib, sys
packages = json.load(sys.stdin)["packages"]
manifest = next(package["manifest_path"] for package in packages if package["name"] == "gpui_renderer_d3d11")
print(pathlib.Path(manifest).parent / "src/shaders.hlsl")')
for module in quad opaque_quad shadow path_tile underline monochrome_sprite subpixel_sprite polychrome_sprite; do
    for stage in vertex:vs fragment:ps; do
        kind=${stage#*:}
        in_wine wine "$tools/fxc.exe" /nologo /T "${kind}_4_1" /E "${module}_${stage%:*}" \
            /Fo "$(windows_path "$shaders/${module}_$kind.cso")" /O3 "$(windows_path "$source")"
    done
done

GPUI_SHADERS_DIR=$shaders PKG_CONFIG_ALLOW_CROSS=1 PKG_CONFIG_PATH='' PKG_CONFIG_LIBDIR=$gstreamer/lib/pkgconfig \
    cargo xwin build --release --locked -p kova-desktop --target x86_64-pc-windows-msvc

rm -rf "$root" "$root.zip"
mkdir -p "$root/bin" "$root/lib/gstreamer-1.0"
cp "$target_directory/x86_64-pc-windows-msvc/release/kova.exe" "$root/bin/"
while read -r plugin; do
    file=$gstreamer/lib/gstreamer-1.0/gst$plugin.dll
    if [ -f "$file" ]; then
        cp "$file" "$root/lib/gstreamer-1.0/"
    else
        echo "skipping $plugin, this GStreamer does not have it"
    fi
done <packaging/gstreamer-plugins.txt

pending=("$root/bin/kova.exe" "$root"/lib/gstreamer-1.0/*.dll)
while [ ${#pending[@]} -gt 0 ]; do
    imports=$(llvm-readobj --coff-imports "${pending[@]}" | sed -n 's/^  Name: //p' | sort -u)
    pending=()
    for import in $imports; do
        if [ -f "$gstreamer/bin/$import" ] && [ ! -f "$root/bin/$import" ]; then
            cp "$gstreamer/bin/$import" "$root/bin/"
            pending+=("$root/bin/$import")
        fi
    done
done
cp "$tools"/runtime/*.dll "$root/bin/"
(cd "$output" && bsdtar -a -cf "$name.zip" "$name")
du -sh "$root" "$root.zip"

if command -v vpk >/dev/null; then
    flat=$output/installer-files
    rm -rf "$flat" "$output/installer"
    mkdir "$flat"
    cp -R "$root"/bin/* "$root/lib" "$flat/"
    vpk '[win]' pack --packId KovaApp --packTitle Kova --packAuthors Kova --packVersion "$version" --packDir "$flat" \
        --mainExe kova.exe --icon assets/kova.ico --aumid kova --runtime win-x64 --noPortable --outputDir "$output/installer"
    rm -r "$flat"
else
    echo "vpk is not installed, so there is no installer"
fi
