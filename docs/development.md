# Development

How to build, run, test and change Laika. For how it works, see [Architecture](architecture.md).

Run `npm` commands from `app`, and `cargo` commands from the repository root.

Laika runs only on Windows, but it can be built from Linux or Windows.

## Build from Linux

This is the tested way, in WSL2. Other Linux systems should work too, but nobody has tried one yet.
You need Node, Rust 1.95 or later from `rustup`, `clang`, `lld` and `llvm`, and:

```sh
rustup target add x86_64-pc-windows-msvc
cargo install --locked cargo-xwin
cd app && npm install
```

`cargo-xwin` downloads the Microsoft C++ runtime and the Windows SDK, which have their own licence
terms.

| Command | Result |
|---|---|
| `npm run linux:build` | Release build: `target/x86_64-pc-windows-msvc/release/laika.exe` |
| `npm run wsl:run` | The same, launched on Windows. Only in WSL2. |
| `npm run wsl:dev` | Debug build with live reload for the UI. Restart it after changing Rust code. Only in WSL2. |

- Close Laika first. Windows won't replace a program that's running.
- The `wsl` commands copy the app to `%LOCALAPPDATA%\laika-dev` and run it there.
- Linker warnings about missing `.pdb` files (`LNK4099`) are harmless.

## Build from Windows

This works on GitHub, but nobody has tried it on a PC yet. You need Node, Rust
with the MSVC toolchain, and Visual Studio Build Tools with "Desktop development with C++". Use a
separate clone on a Windows drive, because `node_modules` can't be shared with WSL2.

| Command | Result |
|---|---|
| `npm install` | Installs dependencies |
| `npm run win:dev` | Debug build with live reload for the UI and Rust |
| `npm run win:build` | Release build: `target\release\laika.exe` |

## Checks

Run these before committing:

```sh
cargo fmt --all --check
cargo clippy -p laika-core --all-targets -- -D warnings
cargo test
cargo xwin clippy -p laika --all-targets --target x86_64-pc-windows-msvc -- -D warnings -A linker_messages
(cd app && npm run typecheck)
```

These are for Linux. On Windows, check the app with
`cargo clippy -p laika --all-targets -- -D warnings` instead of `cargo xwin`.

`cargo test` covers only `core`, and some of its tests only run on Linux. For the tests in
`app/src-tauri`, run `cargo test -p laika` on Windows. From WSL2, build them with this
command, copy the `.exe` it names to a Windows folder, and run it there:

```sh
cargo xwin test -p laika --bins --no-run --target x86_64-pc-windows-msvc
```

There are no automated UI tests. After changing the window, check by hand that the bar's buttons work
while it's collapsed: hidden content has covered them before.

## Release a version

A release is a single portable `laika.exe`. The version is only in the root `Cargo.toml`, and About
shows it. While it starts with 0, raise the last number for fixes and the middle one for anything else.

1. Run the [checks](#checks). GitHub runs the tests, but not the formatting or lints.
2. Change `version` in `Cargo.toml`, and run `cargo check -p laika-core` to update `Cargo.lock`.
3. Commit both as "Release 0.2.0", and push `main`.
4. Start **Release** from the repository's Actions tab, or with `gh workflow run release.yml`. It builds
   and tests the app, and drafts a release with the commit titles since the last one.
5. Edit the notes, and try the draft's `laika.exe` on Windows: the overlay, real audio, and hiding from
   capture.
6. Publish the draft. GitHub then creates the tag, `v0.2.0`, on the commit that was built.

If something is wrong before publishing, push a fix and start the workflow again. It replaces the draft's
program and keeps its notes, so add new changes to them yourself. A published version can't be built
again: release the next one instead, so that one version never means two programs. Don't create tags by
hand.

For a trial run, turn off **Draft a release** when starting it. The program is kept in the Actions tab
for 14 days, as `laika`.

Compiled dependencies are cached until they, Rust, or the workflow change, or for 7 days after their last
use. With a cache, only Laika is compiled.

## Try parts on their own

These need a real speech-to-text server. Set `LAIKA_API_KEY` for the first two if it needs a key.
WAV files must be mono, 16-bit and 16 kHz.

| Command | What it does |
|---|---|
| `cargo run --example transcribe -- URL MODEL FILE [auto\|uk\|ru\|en]` | Sends one file |
| `cargo run --example live -- URL MODEL LANGUAGE words\|phrases ME.wav [OTHERS.wav]` | Plays files at real speed through the live engine and reports delays |
| `cargo run --example ask -- claude\|antigravity COMMAND MODEL read\|all [FILE]… -- QUESTION…` | Asks the AI chat, using a little of your plan. Needs no speech-to-text server. |
| `listen SECONDS URL MODEL LANGUAGE` | Transcribes the real microphone and PC audio in a console |

On Windows, run the last one with `cargo run -p laika --example listen -- …`. From Linux, build it with
`cargo xwin build -p laika --example listen --target x86_64-pc-windows-msvc`.

## Test the app without disturbing yours

- **Separate settings:** a build with another identifier has its own settings and browser data, and
  can run next to your normal Laika. Build it from `app`, and rebuild normally afterwards:

  ```sh
  npx tauri build --no-bundle --runner cargo-xwin --target x86_64-pc-windows-msvc \
    --config '{"identifier":"app.laika.test"}'
  ```

- **Screenshots:** Laika is hidden from them. Turn that off in Settings, or take them through
  the DevTools Protocol.
- **Drive the window:** start the app with the environment variable
  `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port=9222`, then connect with the Chrome
  DevTools Protocol from Windows.
- **Fake the audio and chat there:** replace `window.fetch` in the page and answer `listen` and `ask`
  yourself. Calls to Rust go through it. Intercepting requests with the protocol's Fetch domain missed
  them. Make sure a harmless call is caught before you unmute anything.
- **Test real clicks:** scripted `click()` calls also work on covered buttons. Compare with
  `document.elementFromPoint`.
- **UI only:** serve `app/dist` with `npx vite preview` and define `window.__TAURI_INTERNALS__` in
  the browser before the page loads, to stand in for the Rust side. The README's `docs/images/demo.gif`
  was recorded this way, with an invented desktop and meeting.
- **No real audio:** point Laika at a small local server that returns fixed text.

Unmuting a side opens the real microphone and captures everything the PC plays. Get the user's
agreement before doing that on their PC. Chat tests use their Claude or Google plan. Don't edit or
delete files that belong to Claude Code or Antigravity.

## Conventions

- **Keep `core` free of Tauri and system-specific code.** That belongs in `app/src-tauri`.
- **Keep both sides in step.** The types in `app/src/api.ts` mirror the Rust ones by hand.
- **New settings need a default** in `settings.rs`, so existing files still load.
- **Changing what the AI receives?** `FORMAT_NOTE` in `chat/mod.rs` and `chat-message.ts` describe the
  same format, so change them together.
- **The panel's size is in three places:** `overlay/mod.rs`, `tauri.conf.json` and, without the border
  and bottom row, `App.tsx`. Change them together.
- **File names must differ by more than case and extension.** On Windows, importing `./Transcript`
  could load `transcript.ts` instead of `Transcript.tsx`.
- **App icon:** replace `app/src-tauri/app-icon.png`, run `npx tauri icon src-tauri/app-icon.png` from
  `app`, and delete the `android` and `ios` folders it adds. Credit the author in `About.tsx` and the
  README.
- **Never commit** API keys, recordings, transcripts or server setups.
- **Update the docs with the code.** Record a changed or new choice in [Decisions](decisions.md).
