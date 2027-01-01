# Guidelines for AI agents

Kova is a Matrix client in Rust with a GPUI desktop app, a Jetpack Compose app for Android and a SwiftUI app for iOS. [CONTRIBUTING.md](CONTRIBUTING.md) explains the setup, the local homeserver and releases.

## Priorities

When two goals conflict, the one higher in this list wins.

1. **Correct.** The code does what it claims in every case that can happen, including errors, slow networks and data from strangers.
2. **Safe.** No lost messages, keys or settings. Nothing private leaves the device without the user asking for it.
3. **Simple.** The smallest change that solves the whole problem.
4. **Fast.** Kova stays open all day, so idle means idle.

## Before you change code

- Read the code you touch from end to end, and find every caller of a function before you change it.
- Fix a bug at its cause, in the place every caller goes through, not where it shows.
- Look for an existing helper, type or pattern first.
- Read the source of the pinned dependency version. Do not write against an API from memory.
- Ask when an unclear task would change what you build. Otherwise take the obvious reading and say which one it was.

## Structure

- `kova-core` holds all Matrix logic and knows nothing about any UI. Its public API has no types from the Matrix SDK.
- The apps render state and send commands. They hold no Matrix logic.
- `kova-mobile` only translates between the core and the Android and iOS apps through UniFFI. When a public core type changes, update the bridge and check both apps.
- The web version is `kova-desktop` compiled for the browser. Only `kova-platform`, `kova-livekit` and small `web` modules know about it.
- One responsibility per module. Split a file along real seams when it grows past a few hundred lines. No collections of unrelated helpers.

## Code

- Match the naming, layout and idioms of the code around you.
- Let names and types mainly explain the code, only use comments when they're needed.
- Make wrong states impossible to express where that stays simple.
- Handle every error: pass it on, show it or recover. `unwrap` is for tests, `expect` is for real invariants and names them.
- Treat everything from a homeserver as untrusted: lengths, names, formats and sizes.
- Never hold a lock across an `await`, and never block the UI thread or the async runtime.
- No `unsafe` unless nothing else works. Measure the safe way first and keep the block to one expression.
- No dead code, no unused options, no abstraction with a single use, and no suppressed warnings.
- Give magic numbers a name.

## Performance

- Do no work when nothing changed: no polling, no timers without a purpose, no redraws without a new state.
- No allocations and no scans over whole lists in code that runs per frame.
- Apply changes to lists as diffs, render only what is visible and load history on demand.
- Measure release builds before and after. Do not guess where the time goes.

## Dependencies

- Use the standard library or an existing dependency before adding one.
- A new one has to be maintained, light and work on every platform Kova supports.
- Take the newest stable version from the registry and pin it exactly in the workspace.

## Interface

- Reuse the existing colors, sizes, icons and components. Each is defined in one place per app.
- Keep it calm: no decoration, no motion the user did not cause, and color only where it has a meaning.
- Use the terms of Matrix: space, room, homeserver, direct message.
- Write short, plain sentences. An error says what happened and what to do next.
- Everything works with the keyboard on the desktop, and has a label for screen readers on the phone.

## Build

```sh
cargo run -p kova-desktop
cargo build --release -p kova-desktop
```

For Android, set `ANDROID_HOME` and `ANDROID_NDK_HOME`. Gradle builds the Rust library too. Add `-Pkova.targets=arm64-v8a` for a real phone.

```sh
cd android
./gradlew assembleDebug
adb -s <device> install -r app/build/outputs/apk/debug/app-debug.apk
```

For the web version, `web/build.sh dev` puts a page into `target/web`. See [the setup](docs/build.md#web).

For iOS 18 or newer, follow the [xtool setup for macOS or Linux](docs/build.md#ios). `ios/prepare.sh release` builds the Rust library for an iPhone and generates the Swift bindings.

- Never build `kova-mobile` and `kova-desktop` in one cargo command. The desktop app would lose the system keyring.
- Run one build at a time, they need a lot of memory.

## Test

All of these have to pass before a change is done:

```sh
cargo fmt --check
cargo clippy --workspace --exclude kova-mobile --all-targets -- -D warnings
cargo test --workspace --exclude kova-mobile
```

After a change to `kova-core`, `kova-desktop`, `kova-platform` or `kova-livekit`, also run:

```sh
cargo clippy --target wasm32-unknown-unknown -p kova-desktop -- -D warnings
```

After a change to `kova-core`, `kova-mobile` or `android`, also run:

```sh
cargo ndk -t x86_64 -P 29 clippy -p kova-mobile -- -D warnings
cd android && ./gradlew testDebugUnitTest lintDebug
```

After a change to `kova-core`, `kova-mobile`, `kova-bindgen`, `ios`, shared assets, `Cargo.toml`, `Cargo.lock` or `.github/workflows/ci.yml`, also run the [iOS checks from CI](.github/workflows/ci.yml#L102-L113) locally on Apple silicon with Xcode and an iPhone simulator. Start from the repository root and set `device` to the simulator UDID from `xcrun simctl list devices available`.

```sh
rustup target add aarch64-apple-ios aarch64-apple-ios-sim
cargo clippy --locked --target aarch64-apple-ios -p kova-mobile -- -D warnings
ios/prepare.sh debug aarch64-apple-ios-sim
cd ios && xcodebuild build test -scheme Kova-Package -destination "id=$device"
```

- New logic with a branch, a loop or a parser gets one focused test that fails when the logic breaks. Name it after the behavior.
- Tests sit at the end of the file they test. No mock libraries and no extra test frameworks.
- Try every visible change in the running app against the [local homeserver](CONTRIBUTING.md#local-homeserver), and look at the result.
- Give a test instance its own data with `XDG_DATA_HOME` and `XDG_CONFIG_HOME`. Never use a real account.
- Never use the microphone, camera, speakers or screen of the person you work for in a test. Run the app where these devices do not exist.
- On a device that someone uses, do not touch the installed app, and undo every setting you changed.

## Finish

- Report what you tested and what you did not. Never call a change done while a check fails.
- Say so when you leave a known problem in.
- Update the docs when a change makes them wrong.
- Commit, push, publish or start a CI run only when you are asked to.
- Commits follow Conventional Commits: `fix: room list keeps its order after a restart`.
