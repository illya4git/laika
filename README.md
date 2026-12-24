# Laika

AI meeting assistant. The current goal is a prototype that shows live transcripts of your
microphone ("Me") and system audio ("Others"). It targets Windows and can be built from
Windows or WSL2.

## Use

Laika is a client: it needs a speech-to-text server with an OpenAI-style
`/audio/transcriptions` endpoint, local or cloud. Set its URL, model and API key under Settings,
then press Start. The microphone and speaker buttons mute each side separately; a muted side isn't captured or sent. Wear headphones, or your microphone will also pick up the other people.

### AI chat

The chat runs the official [Claude Code](https://code.claude.com) in the background, using the
account you're signed in to there. Laika never handles that login. Install Claude Code and sign in
first. Laika looks for it in WSL2 by default; if yours is installed on Windows, change the command
in Settings to `claude`.
**Test Claude Code** in Settings checks the command and the login.

The transcript goes to Claude only when you ask a question. Claude has no tools unless you allow
them in Settings, where you can also change the prompt and add context files.

### Privacy

Laika keeps transcripts and chats in memory only. Settings, including the API key, are stored unencrypted in
`%APPDATA%\app.laika.desktop\settings.json`.

## Layout

- `core`: transcription and chat logic in Rust, usable without an app window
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

- `cargo test` runs the core tests, and `npm run typecheck` checks the UI.
- `cargo run --example live` plays WAV files through the live engine against a real server.
- `cargo xwin build -p laika --example listen --target x86_64-pc-windows-msvc` builds a Windows
  console program that transcribes the real microphone and system audio.
