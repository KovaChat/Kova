import? 'local.just'

[private]
default:
    @just --list

[doc('Start the desktop app from the code')]
run *args:
    cargo run -p kova-desktop -- {{ args }}

[doc('Install the release on this computer and restart Kova')]
install:
    #!/usr/bin/env bash
    set -euo pipefail
    cargo install-kova
    pkill -x kova || true
    while pgrep -x kova >/dev/null; do sleep 0.2; done
    nohup "${CARGO_HOME:-$HOME/.cargo}/bin/kova" >/dev/null 2>&1 &

[doc('Format, lint and test the core and the desktop app')]
check:
    cargo fmt --check
    cargo clippy --workspace --exclude kova-mobile --all-targets -- -D warnings
    cargo test --workspace --exclude kova-mobile

[doc('Lint the bridge, then lint and test the Android app')]
check-android: _ndk
    cargo ndk -t x86_64 -P 29 clippy -p kova-mobile -- -D warnings
    cd android && ./gradlew testDebugUnitTest lintDebug

[doc('Build the Android app and install it on the connected device')]
android targets='arm64-v8a': _ndk
    cd android && ./gradlew assembleDebug -Pkova.targets={{ targets }}
    adb install -r android/app/build/outputs/apk/debug/app-debug.apk

[doc('Start the local homeserver')]
server:
    docker compose -f dev/compose.yaml up -d

[doc('Create the test users and their room, once per homeserver')]
seed: server
    dev/seed.sh

[doc('Stop the local homeserver and keep its data')]
server-stop:
    docker compose -f dev/compose.yaml stop

[private]
_ndk:
    @test -n "${ANDROID_HOME:-}" -a -n "${ANDROID_NDK_HOME:-}" || { echo "Set ANDROID_HOME and ANDROID_NDK_HOME first."; exit 1; }
