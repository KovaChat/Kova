# Build it yourself

Most people don't need this, the [ready-made versions](install.md) are easier. You need the newest stable [Rust](https://rustup.rs) and the source:

```sh
git clone https://github.com/KovaChat/Kova.git
cd kova
```

## Linux

On Debian and Ubuntu, build a package and install it:

```sh
packaging/linux/dependencies.sh
cargo build --release --locked -p kova-desktop
packaging/linux/package.sh
sudo apt install ./dist/kova_*_amd64.deb
```

On other distributions, install the matching libraries from [`dependencies.sh`](https://github.com/KovaChat/Kova/blob/main/packaging/linux/dependencies.sh) and the base, good and bad plugins of GStreamer. Then run `cargo install-kova`, which puts `kova` in `~/.cargo/bin`.

## Windows

Install the runtime and the development files of [GStreamer](https://gstreamer.freedesktop.org/download/) for MSVC, then build:

```powershell
$env:GSTREAMER_ROOT = "C:\gstreamer\1.0\msvc_x86_64"
$env:PKG_CONFIG = "$env:GSTREAMER_ROOT\bin\pkg-config.exe"
$env:PKG_CONFIG_PATH = "$env:GSTREAMER_ROOT\lib\pkgconfig"
$env:PATH = "$env:GSTREAMER_ROOT\bin;$env:PATH"
cargo run --release -p kova-desktop
```

## macOS

Needs macOS 13 or newer. Install the runtime and the development package of [GStreamer](https://gstreamer.freedesktop.org/download/), then build the app:

```sh
export GSTREAMER_ROOT=/Library/Frameworks/GStreamer.framework/Versions/1.0
export PKG_CONFIG=$GSTREAMER_ROOT/bin/pkg-config
export PKG_CONFIG_PATH=$GSTREAMER_ROOT/lib/pkgconfig
export MACOSX_DEPLOYMENT_TARGET=13.0
export RUSTFLAGS="-C link-arg=-Wl,-rpath,$GSTREAMER_ROOT/lib -C link-arg=-Wl,-headerpad_max_install_names"
cargo build --release --locked -p kova-desktop
packaging/macos/package.sh
open dist/kova-*.dmg
```

Drag Kova to Applications.

## Android

Needs Android 10 or newer. Install the Android SDK with NDK, connect your phone with USB debugging on, and run:

```sh
cargo install cargo-ndk
rustup target add aarch64-linux-android
cd android
./gradlew assembleDebug -Pkova.targets=arm64-v8a -Pkova.profile=release
adb install -r app/build/outputs/apk/debug/app-debug.apk
```

A build without your own Firebase settings has no push notifications.

## iOS

Needs iOS 18 or newer. Kova builds with [xtool](https://github.com/xtool-org/xtool), on macOS or on Linux. On Linux, install [Swift](https://www.swift.org/install/linux/) too, run `xtool setup` once with a downloaded Xcode `.xip`, and point `SWIFT_TOOLS` at the `bin` folder of Swift if it is not in `~/.local/share/swift`. Then connect your iPhone with USB and run:

```sh
rustup target add aarch64-apple-ios
ios/prepare.sh release
cd ios
xtool dev run --usb
```

xtool asks you to log in with your Apple ID the first time. With a free Apple ID, Kova has to be installed again every 7 days. There are no push notifications on iOS yet.
