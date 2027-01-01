# Contributing to Boni

## Build and test

Install [Rust](https://rustup.rs) 1.96 or newer. Cargo uses the checked-in lockfile to resolve dependencies.

```sh
cargo build --release --locked
cargo test --release --locked
cargo run --release --locked -- picture.jpg
```

The executable is `target/release/boni` on Linux and macOS and `target/release/boni.exe` on Windows. The Linux app needs an X11 or Wayland desktop. Native file dialogs use the desktop's XDG portal. Set `BONI_BACKEND=x11` or `BONI_BACKEND=wayland` to select a Linux backend.

The tests create their own images. On Linux, headless scene tests compare exact drawing fingerprints in `tests/scripts/golden/scenes.txt`. After an intentional UI change, regenerate the fingerprints on Linux with `UPDATE_SCENES=1 cargo test --release --locked the_window_looks_the_same_in_every_scene`.

Run the native window smoke test from a graphical session with `cargo test --release --locked --test drive_window -- --ignored`. Use `boni --screenshot out.png [picture]` to capture a window, or `boni --script file.script` to drive it with scripted input. See `src/automation/script.rs` for the script commands.

## Source layout

- `src/app/` contains the main window, documents, settings, and commands.
- `src/viewer/`, `src/editing/`, `src/effects/`, and `src/image/` cover the canvas, editing tools, effects, and image processing.
- `src/tools/` covers batch processing, search, and comparison. Platform interfaces are in `src/platform/`.
- Shared controls, translations, and scripted testing are in `src/widgets/`, `src/i18n/`, and `src/automation/`.
- `assets/` contains the Boni logo, platform icons, and Linux launcher and installer. Integration tests and scripts are in `tests/`.

## Release a draft

CI builds and tests Ubuntu 22.04 x64, Windows Server 2025 x64, and macOS 15 on Apple Silicon (the macOS release is one universal build: the Intel half is cross-compiled there and joined to the Apple Silicon one with `lipo`). Release files are named `Boni-<version>-<platform>`, for example `Boni-0.3.0-windows-x64.zip`. Update the version in `Cargo.toml` and `Cargo.lock` together. Push the matching tag after the corresponding `main` commit passes CI. For the first release, the tag is `v0.2.0`.

The tag workflow uploads three platform archives and `SHA256SUMS` to a draft. GitHub generates the source archives from the tagged commit. Download the draft assets and verify the checksums. On each target, follow the README, open an image in Boni, and save an edit. On Linux also start Boni from its installed menu entry. Review the draft, assets, and installation instructions before publishing.

When dependencies change, update the release notices from the new lockfile:

```sh
cargo install --locked cargo-about --version 0.9.3 --features cli
cargo about generate --locked --fail -o THIRD-PARTY-NOTICES.html scripts/notices.hbs
```

Check the embedded-font copyright texts in `FONT-NOTICES.txt` against the `fonts/` directory in the locked `epaint_default_fonts` crate.
