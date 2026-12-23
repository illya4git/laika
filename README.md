# Laika

AI meeting assistant. The current goal is a prototype that shows live transcripts of your
microphone ("Me") and system audio ("Others"). It targets Windows and can be built from
Windows or WSL2.

## Layout

- `core`: transcription logic in Rust, usable without an app window
- `app/src`: the React UI
- `app/src-tauri`: the Tauri app around it
- `scripts`: build and launch helpers for WSL2

Run `npm` commands from `app` and `cargo` commands from the root.

## Build from WSL2

Needs Node, Rust, `clang`, `lld`, `llvm`, and:

```sh
rustup target add x86_64-pc-windows-msvc
cargo install --locked cargo-xwin
cd app && npm install
```

`cargo-xwin` downloads the Microsoft C++ runtime and Windows SDK, which have their own licence terms.

| Command | Result |
|---|---|
| `npm run wsl:dev` | Debug build launched on Windows. UI edits reload live; restart it after changing Rust code. |
| `npm run wsl:build` | Release build: `target/x86_64-pc-windows-msvc/release/laika.exe` |
| `npm run wsl:run` | Release build, launched on Windows |

The launch commands copy the app to `%LOCALAPPDATA%\laika-dev`. Linker warnings about missing
`.pdb` files (`LNK4099`) are harmless.

## Build from Windows

Needs Node, Rust (MSVC toolchain), and Visual Studio Build Tools with "Desktop development with C++".
Use a separate clone on a Windows drive, because `node_modules` can't be shared with WSL2.

| Command | Result |
|---|---|
| `npm install` | Installs dependencies |
| `npm run win:dev` | Debug build with live reload for UI and Rust |
| `npm run win:build` | Release build: `target\release\laika.exe` |

## Test

`cargo test` runs the core tests. `npm run typecheck` checks the UI.
