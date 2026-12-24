# Development

How to build, run, test and change Laika. For how it works, see [Architecture](architecture.md).

Run `npm` commands from `app`, and `cargo` commands from the repository root.

## Build on Linux

On Debian 13 you need Node, Rust 1.95 or later from `rustup`, and:

```sh
sudo apt install build-essential libwebkit2gtk-4.1-dev libpulse-dev librsvg2-dev
cd app && npm install
```

| Command | Result |
|---|---|
| `npm run linux:dev` | Debug build with live reload for the UI and Rust |
| `npm run linux:build` | Release build: `target/release/laika` |
| `npm run linux:deb` | Debian package in `target/release/bundle/deb` |

Install the package from the repository root with
`sudo apt install ./target/release/bundle/deb/laika_0.1.0_amd64.deb`, and remove it with
`sudo apt remove laika`. Your settings stay. Installing the same version again needs `--reinstall`.

- A package only works on systems at least as new as the one it was built on. Built on Debian 13, it
  needs glibc 2.39 or later, so it doesn't run on Debian 12.
- `tauri.linux.conf.json` changes the product name to `laika`, so that the menu entry becomes
  `laika.desktop`. Wayland desktops use that name to find the window's icon. The name people see comes
  from `laika.desktop`.

## Build for Windows from WSL2

This is the tested way for Windows. You need Node, Rust 1.95 or later, `clang`, `lld` and `llvm`, and:

```sh
rustup target add x86_64-pc-windows-msvc
cargo install --locked cargo-xwin
cd app && npm install
```

`cargo-xwin` downloads the Microsoft C++ runtime and the Windows SDK, which have their own licence
terms.

| Command | Result |
|---|---|
| `npm run wsl:run` | Release build, launched on Windows |
| `npm run wsl:dev` | Debug build with live reload for the UI. Restart it after changing Rust code. |
| `npm run wsl:build` | Release build only: `target/x86_64-pc-windows-msvc/release/laika.exe` |

- Close Laika first. Windows won't replace a program that's running.
- The launch commands copy the app to `%LOCALAPPDATA%\laika-dev` and run it there.
- Linker warnings about missing `.pdb` files (`LNK4099`) are harmless.

## Build from Windows

This should work, but nobody has tried it yet. You need Node, Rust with the MSVC toolchain, and
Visual Studio Build Tools with "Desktop development with C++". Use a separate clone on a Windows
drive, because `node_modules` can't be shared with WSL2.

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

On Linux, also check the app itself:

```sh
cargo clippy -p laika --all-targets -- -D warnings
cargo test -p laika
```

`cargo test` covers only `core`. To run the tests in `app/src-tauri` on Windows, build them with
this command, copy the `.exe` it names to a Windows folder, and run it there:

```sh
cargo xwin test -p laika --bins --no-run --target x86_64-pc-windows-msvc
```

There are no automated UI tests. After changing the window, check by hand that the bar's buttons work
while it's collapsed: hidden content has covered them before.

To only type-check the Linux code on a PC without its libraries, put a fake `pkg-config` first on the
path that answers `--modversion` with a high version. Use a separate `CARGO_TARGET_DIR`. This can't
show whether the app runs.

## Try parts on their own

These need a real speech-to-text server. Set `LAIKA_API_KEY` for the first two if it needs a key.
WAV files must be mono, 16-bit and 16 kHz.

| Command | What it does |
|---|---|
| `cargo run --example transcribe -- URL MODEL FILE [auto\|uk\|ru\|en]` | Sends one file |
| `cargo run --example live -- URL MODEL LANGUAGE words\|phrases ME.wav [OTHERS.wav]` | Plays files at real speed through the live engine and reports delays |
| `cargo run --example ask -- claude\|antigravity COMMAND MODEL none\|read\|all [CONTEXT]… -- QUESTION…` | Asks the AI chat, using a little of your plan. Needs no speech-to-text server. |
| `listen SECONDS URL MODEL LANGUAGE` | Transcribes the real microphone and PC audio in a console |

On Linux, run the last one with `cargo run -p laika --example listen -- …`. For Windows, build it with
`cargo xwin build -p laika --example listen --target x86_64-pc-windows-msvc`.

## Test the app without disturbing yours

- **Separate settings:** a build with another identifier has its own settings and browser data, and
  can run next to your normal Laika. Build it from `app`, and rebuild normally afterwards:

  ```sh
  npx tauri build --no-bundle --runner cargo-xwin --target x86_64-pc-windows-msvc \
    --config '{"identifier":"app.laika.test"}'
  ```

- **Screenshots:** Laika is hidden from them on Windows. Turn that off in Settings, or take them through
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
  the browser before the page loads, to stand in for the Rust side.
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
