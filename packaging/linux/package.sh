#!/bin/sh
set -eu
cd "$(dirname "$0")/../.."
binary=${1:-target/release/kova}
output=${2:-dist}
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
name=kova-$version-linux-x86_64
root=$output/$name

rm -rf "$root"
install -Dm755 "$binary" "$root/usr/bin/kova"
install -Dm644 packaging/linux/kova.desktop "$root/usr/share/applications/kova.desktop"
install -Dm644 LICENSE.md "$root/usr/share/doc/kova/copyright"
install -Dm644 assets/kova-icon.svg "$root/usr/share/icons/hicolor/scalable/apps/kova.svg"
tar -C "$root" -czf "$output/$name.tar.gz" usr

mkdir -p "$root/DEBIAN" "$output/shlibdeps/debian"
printf 'Source: kova\n\nPackage: kova\nArchitecture: amd64\n' > "$output/shlibdeps/debian/control"
depends=$(cd "$output/shlibdeps" && dpkg-shlibdeps -O "$(realpath "../$name/usr/bin/kova")" | sed -n 's/^shlibs:Depends=//p')
cat > "$root/DEBIAN/control" <<EOF
Package: kova
Version: $(echo "$version" | sed 's/-/~/')
Architecture: amd64
Section: net
Priority: optional
Maintainer: Kova
Depends: $depends, gstreamer1.0-plugins-base, gstreamer1.0-plugins-good, gstreamer1.0-plugins-bad
Recommends: gstreamer1.0-libav, gstreamer1.0-pipewire, pipewire-pulse | pulseaudio, xdg-desktop-portal, libva2, libva-drm2, libgbm1
Description: Matrix chat client
 Text, voice and video rooms, calls and screen sharing over Matrix.
EOF
dpkg-deb --root-owner-group --build "$root" "$output/kova_${version}_amd64.deb"
rm -rf "$root" "$output/shlibdeps"
