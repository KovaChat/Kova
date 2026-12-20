#!/bin/sh
set -eu
cd "$(dirname "$0")"
root=$(cd .. && pwd)
profile=${1:-debug}
target=${2:-aarch64-apple-ios}
export IPHONEOS_DEPLOYMENT_TARGET=18.0

if [ "$(uname)" = Linux ]; then
    sdks=$HOME/.swiftpm/swift-sdks/darwin.artifactbundle/Developer/Platforms
    export SDKROOT="$sdks/iPhoneOS.platform/Developer/SDKs/iPhoneOS.sdk"
    tools=${SWIFT_TOOLS:-$HOME/.local/share/swift/usr/bin}
    wrappers=$root/target/ios-tools
    mkdir -p "$wrappers"
    for compiler in clang clang++; do
        printf '#!/bin/sh\nexec "%s" -isysroot "%s" "$@"\n' "$tools/$compiler" "$SDKROOT" >"$wrappers/ios-$compiler"
    done
    cat >"$wrappers/xcrun" <<WRAPPER
#!/bin/sh
case "\$*" in
*--show-sdk-path*) echo "$SDKROOT" ;;
*clang++*) echo "$wrappers/ios-clang++" ;;
*clang*) echo "$wrappers/ios-clang" ;;
*) for tool; do :; done; echo "$tools/llvm-\$tool" ;;
esac
WRAPPER
    chmod +x "$wrappers"/*
    export PATH="$wrappers:$PATH"
    export CC_aarch64_apple_ios="$wrappers/ios-clang" CXX_aarch64_apple_ios="$wrappers/ios-clang++"
    export AR_aarch64_apple_ios="$tools/llvm-ar" RANLIB_aarch64_apple_ios="$tools/llvm-ranlib"
    export CARGO_TARGET_AARCH64_APPLE_IOS_LINKER="$wrappers/ios-clang"
fi

flags=
[ "$profile" = release ] && flags=--release
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$root/target/ios}"
cargo rustc --locked $flags -p kova-mobile --lib --target "$target" --crate-type staticlib
library=$CARGO_TARGET_DIR/$target/$profile/libkova.a

mkdir -p .library .resources Sources/KovaCore Sources/kovaFFI/include
ln -sf "$library" .library/libkova.a

bindings=$CARGO_TARGET_DIR/bindings
env -u SDKROOT cargo run --locked -q -p kova-bindgen -- generate --library "$library" --language swift --no-format --out-dir "$bindings"
update() { cmp -s "$1" "$2" || cp "$1" "$2"; }
update "$bindings/kova.swift" Sources/KovaCore/kova.swift
update "$bindings/kovaFFI.h" Sources/kovaFFI/include/kovaFFI.h
update "$bindings/kovaFFI.modulemap" Sources/kovaFFI/include/module.modulemap
[ -f Sources/kovaFFI/kovaFFI.c ] || echo '#include "kovaFFI.h"' >Sources/kovaFFI/kovaFFI.c

for font in IBMPlexMono-Regular IBMPlexSans-Italic IBMPlexSans-Medium IBMPlexSans-Regular IBMPlexSans-SemiBold KovaIcons; do
    update "../assets/fonts/$font.ttf" ".resources/$font.ttf"
done
update PrivacyInfo.xcprivacy .resources/PrivacyInfo.xcprivacy
for sound in Ringtone Message Invite Mute Unmute Deafen Undeafen; do
    update "$sound.wav" ".resources/$sound.wav"
done
for picture in AppIcon Wordmark; do
    update "$picture.png" ".resources/$picture.png"
done
