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

## Web

The web version is the desktop app, compiled for the browser. You need [Bun](https://bun.sh) and the [`wasm-bindgen`](https://crates.io/crates/wasm-bindgen-cli) tool in the version that `Cargo.lock` names.

```sh
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version 0.2.132 --locked
web/build.sh
```

You can use the hosted version at [web.kova.alessiodam.dev](https://web.kova.alessiodam.dev), or take the finished `-web.tar.gz` from a [release](https://github.com/KovaChat/Kova/releases).

Put the files from `target/web` on any web server. It has to

- use `https`, because browsers only allow calls, encryption and notifications there. `http://localhost` works for a test.
- have its own domain or subdomain, because every page on the same domain can read what Kova stores.
- send `.wasm` files as `application/wasm`, compressed with Brotli if possible. That makes 13 MB out of 58 MB.
- send the header `Content-Security-Policy: frame-ancestors 'none'`, so no other page can embed Kova.

Kova runs in one tab at a time. A browser has no keyring, so your login and your keys are in the storage of the browser. Turn on the app password under **Settings > Accounts** to encrypt the login, and only use a Kova from someone you trust.

Kova asks its server once a day for a newer version, and offers a reload when there is one. Put the whole `target/web` there each time, because `index.html` names the version.

Chrome and Edge can install Kova as an app under **Settings > Advanced**. It then has its own window and icon, the icon shows when something waits, and the browser can open it when you log in.

The browser sets a few limits. There is no tray and no choice of the video encoder, Kova can't show a saved file in its folder, some video formats don't play, and links to media on other websites only play if that website allows it. When you share your screen, the browser decides which sound it can share.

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
