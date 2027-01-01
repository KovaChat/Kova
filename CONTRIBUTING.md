# Contributing

Thanks for helping with Kova. Bug reports, ideas, fixes and tests on systems we don't have are all welcome.

- **Found a bug or want a feature?** Open an [issue](https://github.com/KovaChat/Kova/issues/new/choose).
- **Have a question?** Ask in the [discussions](https://github.com/KovaChat/Kova/discussions) or the Matrix space [#kova:alessiodam.dev](https://matrix.to/#/%23kova%3Aalessiodam.dev).
- **Want to write code?** Issues marked [good first issue](https://github.com/KovaChat/Kova/labels/good%20first%20issue) are a good start. For anything bigger than a fix, open an issue first, so you don't build something that doesn't fit.

## Set up

Install the newest stable [Rust](https://rustup.rs) and the libraries of your system, as described in [Build it yourself](https://kova.alessiodam.dev/build/). On Debian and Ubuntu, `packaging/linux/dependencies.sh` installs them. Then start Kova:

```sh
cargo run -p kova-desktop
```

The first build takes a while.

With [just](https://just.systems) installed, `just` lists short commands for everything below. Your own recipes go into `local.just`, which the `justfile` loads if it is there.

| Path | What is in it |
| --- | --- |
| `crates/kova-core` | Everything about Matrix, without any interface |
| `crates/kova-desktop` | The desktop app and the web version, made with GPUI |
| `crates/kova-platform` | Files, time, tasks and the page, for the system and the browser |
| `crates/kova-livekit` | The LiveKit client of the browser, with the interface of the Rust one |
| `crates/kova-mobile` | The bridge between the core and phones |
| `android` | The Android app, made with Jetpack Compose |
| `ios` | The iOS app, made with SwiftUI |
| `web` | The page around the web version and its build script |
| `docs` | The documentation site |

## Local homeserver

With Docker you get a homeserver with voice and video at `http://localhost:8008`. The seed creates the users `alice` and `bob`, each with the name as password, and a room with both of them. Run it once.

```sh
docker compose -f dev/compose.yaml up -d
dev/seed.sh
```

`docker compose -f dev/compose.yaml down -v` deletes everything again.

## Checks

```sh
cargo fmt --check
cargo clippy --workspace --exclude kova-mobile --all-targets -- -D warnings
cargo test --workspace --exclude kova-mobile
```

If you changed `kova-core`, `kova-mobile` or `android`, run these too. They need the Android SDK with NDK, `cargo-ndk`, and `ANDROID_HOME` and `ANDROID_NDK_HOME`.

```sh
cargo ndk -t x86_64 -P 29 clippy -p kova-mobile -- -D warnings
cd android && ./gradlew testDebugUnitTest lintDebug
```

If you changed `kova-core`, `kova-desktop`, `kova-platform`, `kova-livekit` or `web`, check the web version too. [Build it yourself](https://kova.alessiodam.dev/build/#web) lists the tools.

```sh
cargo clippy --target wasm32-unknown-unknown -p kova-desktop -- -D warnings
web/build.sh dev
python3 -m http.server -d target/web 8090
```

## Documentation

The site at [kova.alessiodam.dev](https://kova.alessiodam.dev) is built from `docs` with [Zensical](https://zensical.org). With [uv](https://docs.astral.sh/uv/) you can preview it while you write:

```sh
uvx zensical@0.1.6 serve
```

Add new pages to `nav` in `zensical.toml`. Every change on `main` is published.

## Pull requests

- Keep each one to a single topic. Small ones get merged faster.
- Match the code around you. Names explain the code, so there are no comments.
- Add a test when you add logic that can break.
- Say how you tested it, and add screenshots when something looks different.
- The title becomes the commit, so write it like `fix: room list keeps its order after a restart`. Use `feat`, `fix`, `perf`, `refactor`, `docs`, `test` or `chore`.

If you use an AI tool, give it [AGENTS.md](AGENTS.md), and read and test everything before you send it. You answer for the code, not the tool.

## Releases

Versions follow [SemVer 2.0](https://semver.org). To release, raise `version` in `Cargo.toml`, merge that, and push a tag with the same version, like `v1.2.3` or `v1.2.3-beta.1`. The `release` workflow refuses any other tag, builds the packages for all systems and publishes them.

The desktop app has three update channels:

- **Stable** offers releases without a suffix.
- **Release candidate** also offers versions like `v1.2.3-rc.1`.
- **Dev** also offers the newest build of `main`. After every push, the `ci` workflow puts the new files into the prerelease `dev`, removes the old ones, and writes the commit and the time into its description.

## License

By contributing you agree that your work is published under the [license of Kova](LICENSE.md), which does not allow commercial use.
