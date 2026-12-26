# Decisions

Why Laika is built the way it is. [Architecture](architecture.md) describes the result.

Each entry gives the decision, the reasons, and what would make us **revisit** it. When you change
one, update its entry and keep a line about what it replaced. Measurements are from December 2026
on one PC (RTX 3080, i5-13400), and are only a rough guide.

**Contents**

- Platform: [1 Windows only](#1-windows-only) · [2 Tauri](#2-tauri-with-rust-and-react) ·
  [3 Building](#3-build-from-linux-or-windows) · [4 Repository layout](#4-repository-layout) ·
  [34 Releases](#34-releases-are-portable-and-drafted-from-main)
- Speech: [5 Client only](#5-laika-is-only-a-client) · [6 One API](#6-one-openai-style-api-for-local-and-cloud) ·
  [7 No default model](#7-no-default-model) · [8 Languages](#8-the-user-says-whether-the-model-detects-the-language) ·
  [9 Word by word](#9-word-by-word-by-transcribing-again) · [10 Speech detection](#10-local-speech-detection-in-pure-rust)
- Audio: [11 Two streams](#11-two-separate-streams) · [12 Headphones](#12-headphones-are-assumed)
- Data: [13 Nothing saved](#13-transcripts-and-chats-arent-saved) · [14 Plain-text settings](#14-settings-are-plain-text)
- Chat: [15 Claude Code](#15-the-chat-runs-the-users-claude-code) · [16 Logins](#16-laika-never-touches-the-logins) ·
  [17 Processes](#17-one-process-per-conversation) · [18 Prompt](#18-the-users-prompt-is-the-system-prompt) ·
  [19 Tools](#19-tools-are-off-by-default-and-limited-by-flags) · [20 Links and images](#20-answers-show-no-links-or-images) ·
  [29 Antigravity](#29-antigravity-works-like-claude-code) ·
  [30 Files](#30-the-ai-gets-copies-of-files-in-one-folder)
- Window: [23 Overlay](#23-one-overlay-window-with-two-states) ·
  [24 Hidden](#24-hidden-from-screen-capture-the-taskbar-and-the-tray) ·
  [25 No Start or Stop](#25-unmuting-is-starting) · [26 One Clear](#26-one-clear-for-transcript-and-chat) ·
  [27 Styling](#27-tailwind-lucide-and-native-controls) · [28 Credits](#28-credits-are-in-the-app)
- [Planned](#planned) · [Possible](#possible-not-decided) · [Decided against](#decided-against)

## Platform

### 1. Windows only

The features that make Laika useful in a call depend on Windows. Linux has no way for an app to hide
from screen sharing, and Wayland doesn't let one place its window, stay on top, take a hotkey or take
silent screenshots. We also can't maintain and test two systems.

This replaced "Windows and Linux" in December 2026, along with decisions 21 (audio through the
PulseAudio API) and 22 (a `.deb` package). Capturing audio did work on Linux. The overlay was never run
there. The last commit with that code is `3115294`.

**Revisit** if Linux desktops support such overlays and someone can maintain it, or when there's demand
for macOS.

### 2. Tauri, with Rust and React

- **Tauri over Electron:** it uses the system's web view instead of bundling a browser, and Rust
  handles audio capture well.
- **Over a web app:** a browser asks what to share every time, and can't capture PC audio freely.
- **React** is the framework the maintainer knows best.

We stay on Tauri 2, because version 3 was still an alpha.

### 3. Build from Linux or Windows

Development happens in WSL2, so the app is cross-compiled there with `cargo-xwin`, and launched on
Windows. Nothing in the build itself needs WSL2. Building on Windows uses the normal
tools, and releases are built that way on GitHub. `core` still runs on Linux, which keeps its tests fast.

### 4. Repository layout

`core` is a separate crate, so its tests build in seconds without Tauri, and command-line tools can
use it without a window. The compiler also enforces that boundary.

All Node files stay in `app`, which follows Tauri's standard layout. The root holds only the Rust
workspace, so both crates share one lockfile and one build folder.

### 34. Releases are portable and drafted from main

The workflow is started by hand. The release stays a draft, because nothing automated can test the
overlay, real audio or hiding from capture.

- **Publishing creates the tag.** This replaced starting the build with a tag. A tag can no longer differ
  from the version, a failed build leaves none behind, and runs on `main` can share a cache.
- **Portable, without an installer.** It's one file to download and replace. WebView2 has to be there
  already, which it is on Windows 11 and most Windows 10 PCs.
- **No checks on each change.** One maintainer who runs them before committing gains little. This
  replaced a workflow with separate jobs for Linux and Windows, which took 25 minutes and compiled the
  dependencies three times. Six of `core`'s tests need a Unix shell, so they only run on Linux.
- **The tests use the release build's settings**, so they reuse most of its dependencies.
- **Compiled dependencies are cached** for hotfixes, which often follow a release within days. In a test
  on one PC, a build with tests took 19 seconds instead of 100, with a cache of 415 MB. The cache's key
  leaves out Laika's own version, which would otherwise change it with each release.
- **Only the job that makes the draft can write to the repository.** The build runs code from hundreds
  of dependencies.

**Revisit** checks on each change when others contribute. Before sharing releases widely, consider
signing them, because Windows may warn about unsigned downloads.

## Speech

### 5. Laika is only a client

Users point Laika at a server by URL. The app, its scripts and this repository don't install, start
or manage one. Server setups used for testing stay out of git.

This keeps large models and GPU drivers out of the app, and lets a weak PC use a stronger one.

### 6. One OpenAI-style API for local and cloud

Local and cloud servers get the same request, so switching only means changing settings. Laika
relies on nothing but the `text` in the answer, because other fields differ between servers.

**Full endpoints are accepted too**, because of Azure. Its OpenAI-style address answered
`DeploymentNotFound` for a transcription deployment, while the full endpoint shown in its portal
worked. Laika doesn't detect providers: it only checks how the URL ends.

**Revisit** if a streaming API becomes common across servers. It would replace decision 9.

### 7. No default model

The model depends on the user's server, so they enter it themselves, and Laika's interface doesn't
name or recommend any. Unmuting without one asks for it. This replaced Parakeet as the default. We
still test with it, for the reasons below.

Ukrainian comes first, then Russian and English. Word errors on 25 clips per language, and the delay
for two people speaking at once with 5 seconds of audio each:

| Model | Ukrainian | Russian | English | GPU delay | Delay on 4 CPU cores |
|---|---|---|---|---|---|
| Parakeet TDT 0.6B v3 | 5.5% | 3.7% | 5.8% | 0.36 s | 1.9 s |
| Whisper large-v3 | 7.4% | 4.4% | 4.1% | 1.26 s | – |
| Whisper large-v3 turbo | 7.8% | 4.8% | 5.2% | 0.58 s | – |
| Whisper small | 21.4% | 7.8% | 6.3% | – | 3.9 s |
| Whisper base | 45.4% | 20.0% | 8.2% | – | 2.0 s |

The clips are clean read speech from [FLEURS](https://huggingface.co/datasets/google/fleurs), so
real meetings will do worse, and the top three are close. Parakeet also has the best chance on a PC
without a GPU: Whisper pads every request to 30 seconds, while Parakeet's cost follows the length of
the audio.

**Revisit** with recordings of real meetings.

### 8. The user says whether the model detects the language

Parakeet always detects the language and ignores the one it's sent. The API has no way to ask a
model about this, so the language setting offers "Detected by the model", which is the default because
it works with any model. It replaced a checkbox that disabled a separate picker: both sent the
same request as "Auto".

An earlier version guessed from the model's name. That was removed: a guess can be wrong, and it's
simpler if only the user changes the setting.

Detection is less reliable than choosing a language. From the first 1.5 seconds of speech, Whisper
turbo recognised Ukrainian in only 11 of 25 clips, mostly taking it for Russian.

### 9. Word by word, by transcribing again

Seeing words appear while someone speaks makes a transcript feel live. Because the API doesn't
stream, Laika sends the growing phrase again about once a second, and settles the words that two
passes agree on.

The price is many more requests: about 60 in a 49-second test with two speakers. "Phrase by phrase"
is there for slow or paid servers.

- **The first pass waits for 1.5 seconds.** With less audio, Parakeet often guessed in the wrong
  language.
- **The final pass replaces everything**, since it has the most context.

### 10. Local speech detection in pure Rust

Detecting speech on the PC ends phrases at natural pauses and keeps silence away from the server,
which saves money and stops Whisper from inventing text. `earshot` needs no native libraries, so it
cross-compiles cleanly, unlike options built on ONNX Runtime.

The 160 ms minimum lets through a short "так" at the cost of an occasional breath or click.

## Audio

### 11. Two separate streams

The microphone and PC audio are captured and transcribed separately. That labels "Me" and "Others"
without speaker recognition, and lets each side be muted. Other people aren't told apart.

The system converts both streams to 16 kHz mono, so Laika needs no resampling code. Muting closes the
device instead of ignoring its audio, so Windows should also stop showing the microphone as in use.
The streams start and end separately, so lines are ordered by the time of day.

### 12. Headphones are assumed

There's no echo cancellation. **Revisit** if people use Laika with speakers. Windows has a built-in
option to try first.

## Data

### 13. Transcripts and chats aren't saved

Laika keeps everything in memory, because the prototype has no need to save it. Claude Code is told not
to save sessions, since it has an option for that. Antigravity has none, so its chats stay on disk.
Laika never deletes or changes another program's files. What a cloud server, Anthropic or Google keeps
is up to them.

### 14. Settings are plain text

The API key is stored unencrypted, to keep the prototype simple. **Revisit** before a public
release. Windows Credential Manager is the obvious place.

## Chat

### 15. The chat runs the user's Claude Code

Users can ask questions with a Claude subscription they already have, without an API key. Through
WSL2, the first words of an answer usually arrive in 1–3 seconds.

Calling a model API directly would be simpler, and is [planned](#planned) for later.

The command is editable. It defaults to the native `claude`, which is the simplest setup
for users. This replaced a default that went through WSL2. A command that starts with `wsl` still
works, so older settings keep working.

**npm installs aren't supported.** npm puts a script, `claude.cmd`, on the path instead of
a program. In a test, `cmd` dropped everything after the first line of the prompt without an error,
including the option that turns tools off. PowerShell tried to run the prompt as code. Stop also left
the program running in both. So Laika starts programs directly and refuses batch files.
**Revisit** if people ask for it: npm's package contains a real `claude.exe` that Laika could look up.

### 16. Laika never touches the logins

Laika launches the unmodified programs, and the user signs in to them themselves. Don't add a login to
Laika, read or store tokens, or send one person's requests through another's plan.

[Anthropic's terms](https://code.claude.com/docs/en/legal-and-compliance) rule those out, but say that
users may sign in to the unmodified Claude Code with their own subscription. Products may run it if it's
unmodified, keeps all its sign-in methods, and each user pays for their own use. Laika does all three.
The [help centre](https://support.claude.com/en/articles/15036540-use-the-claude-agent-sdk-with-your-claude-plan)
says that `claude -p` draws on the plan's normal limits.

Two points stay unclear. The terms tell developers who build products to use API keys, and products that
run Claude Code need Anthropic's Commercial Terms, which we haven't checked for a free tool.

**We publish without asking first.** This replaced a plan to ask Anthropic before publishing, because
nothing we found requires it. The README tells users that Laika isn't affiliated, and that their account
could be affected. This is our reading in December 2026, not legal advice.

**Revisit** if Anthropic objects or changes these terms. The chat could then need an API key.

[Antigravity's terms](https://antigravity.google/terms) rule out the same things, but expressly allow
running the unmodified program behind another interface.

### 17. One process per conversation

A running process remembers the conversation, so follow-ups send only what changed in the
transcript. That saves the user's plan in long meetings.

A process can't change its model or forget anything. When that's needed, or after Stop, Laika starts
a new one and sends it everything still relevant. This also means that Laika relies only on
documented flags, with no special messages for stopping or switching.

Clear starts over too, and removes earlier answers, because they quote the cleared meeting.

### 18. The user's prompt is the system prompt

- **It applies to the whole conversation**, unlike text added to the first message.
- **It keeps instructions apart from the transcript**, which is untrusted.
- **It replaces Claude Code's coding instructions.** Requests started at only about 900 tokens in a
  test.

Laika always adds its fixed note, so that any prompt works with the transcript format.

### 19. Tools are off by default, and limited by flags

Anything said on a call ends up in the prompt, so someone could try to give Claude orders. A prompt
asking Claude not to use tools isn't a guarantee, so the limits are enforced by the program's options.
The AI can always read the files that the user added in the chat, and nothing else. "Allow all tools"
shows a warning. This replaced three levels, because a separate one for reading had no use once files
are added on purpose.

### 20. Answers show no links or images

An answer may be shaped by what was said on a call. A link could lead somewhere harmful, and loading
an image could send data out.

### 29. Antigravity works like Claude Code

Users can pick Antigravity CLI instead, with a Google plan they already have. Everything should work
roughly the same, so both share the process handling, the prompt and the transcript format. Tested with
`agy` 1.6.4: the first words arrived in 2.5–4.5 seconds for a transcript of 400 lines, and in 1.3–2.2
for follow-ups.

- **Its headless mode, not its ACP server.** Headless mode exchanges JSON lines like Claude Code does.
  ACP would need a second protocol. **Revisit** if Laika gives the AI its own tools.
- **The prompt goes into an agent file**, because there's no option for it. The file is in Laika's own
  folder, so nothing is written to the user's Antigravity settings. Leaving out the default parts cut a
  request from about 12,000 tokens to 500, or 2,700 with the tool for reading files.
- **Permissions are set for each process.** In a test they replaced the user's saved ones. The usual
  mode, "auto", would read any file without asking, so Laika turns it off unless all tools are on.
- **The model lists are fixed**, as for Claude. `agy models` could fill them, but it lists each model
  once per effort level.
- **Settings says what Google may do with chats**, because that's less obvious than with a paid API.

### 30. The AI gets copies of files in one folder

Files belong to a meeting, so they're added next to the question and not in Settings, where they were
before. Laika copies them into a folder of its own, and the AI runs in it.

- **It's simpler.** Both programs can read the folder they run in, so there are no rules for single
  files, whose form differs between programs and systems.
- **The originals are safe.** Without all tools, the AI can't even read them. The price is that later
  edits are only seen after adding the file again.
- **Files only, no folders**, so it's always clear what the AI has.
- **Gone when Laika quits**, like the transcript. Clear keeps them, because the next meeting may need
  the same ones. **Revisit** if people keep adding the same files.
- **Removing a file starts a new process**, because a running one can't forget what it read.

### 31. Attachments belong to a question, context to the session

A screenshot or document often matters for one question only, so it can be pasted or picked right in the
chat. Files for the whole session stay in a separate pane, now called Context.

- **The AI opens attachments itself**, like context files. Sending pictures inside the message would
  save a step, but each program would need its own format.
- **Clear removes attachments but not context**, because they're part of the chat.
- **The picker is the web view's**, unlike the one for context. It gives the same file objects as the
  clipboard, so both share one path, with thumbnails.
- **Text wins when pasting.** Word and Excel also put a picture of the copied text on the clipboard.
- **No drag and drop.** Dragging files across a shared screen doesn't suit a hidden window.
- **Laika warns before every file picker** while it's hidden from capture, because the picker isn't.

### 32. Laika takes its own screenshots

Windows' screenshot tool shows an overlay that others may see on a shared screen. Laika's hotkey shows
nothing, and Laika itself isn't in the picture while it's hidden from capture.

- **The whole screen that the mouse is on.** In a call, the active window is often not the one with the
  slides, and choosing an area would need an overlay.
- **Only the user takes them.** They see the picture before it's sent. **Revisit** when the AI gets its
  own tools.
- **Copied with GDI**, the oldest way. The newer Windows.Graphics.Capture can draw a border around the
  screen while it works.

### 33. Quick prompts send at once

In a call there's no time to type, so a button or hotkey sends the prompt without another step.

- **They're kept apart from the chat settings.** A change to those starts a new process.
- **A hotkey opens the panel**, because the answer is what the user wants to see.
- **They don't interrupt an answer.** Stopping ends the process, and the next question would have to send
  everything again.
- **The default prompts name the meeting's language.** Laika's prompt asks for the language of the
  question, and these are in English.

## Window

### 23. One overlay window with two states

A meeting assistant is needed next to other apps, not instead of them. So Laika is a small bar that
stays on top and grows into a panel. This replaced a normal window with a header. The bar is always
visible while Laika runs, so there's nothing to bring back and no doubt whether it's listening.

- **One window, not two**, so the transcript and chat need no syncing.
- **Cut, not resized.** The user compared both on Windows. Resizing looked jittery, and cutting didn't.
- **Translucent without blur.** Windows' acrylic blur looked like a solid background.
- **Dark only**, because light translucent panels are hard to read over other windows.

### 24. Hidden from screen capture, the taskbar and the tray

Laika shows private notes, so it shouldn't appear when the user shares their screen. Windows leaves
protected windows out of captures. Dropdowns and tooltips are separate windows there, but tests showed
that they're protected too. A setting turns this off, for example to report a bug with a screenshot.

Only one Laika can run at a time. Two bars would transcribe the same call twice and compete for the
hotkey.

Without a taskbar or tray entry, Quit is a button in the panel. It asks first if there's something to
lose.

### 25. Unmuting is starting

A side that's on is transcribed, and one that's off isn't. Start and Stop only added a second switch
for the same thing. Both sides are off when Laika opens, so opening it never turns on the microphone.

### 26. One Clear for transcript and chat

Clearing only one left a chat about a meeting that Claude no longer saw. This replaced separate
"Clear" and "New chat" buttons. Nothing is saved, so there's a short Undo instead of a question.

### 27. Tailwind, Lucide and native controls

Tailwind keeps styles next to the markup. Lucide provides the icons, which replaced a few drawn in the
code once more were needed. Dropdowns and tooltips are the browser's own: they work with the keyboard
and are hidden from capture, so a component library would add little.

### 28. Credits are in the app

Flaticon requires credit for the app icon, and most open-source licences require their text to come
with the app. Settings > About has both. The licence list is generated with each build for the system
being built, so it can't fall behind the dependencies.

The icon's link is the only one that Laika opens in the browser, and Tauri's permissions allow nothing
else. Links in answers stay off, for the reason in
[decision 20](#20-answers-show-no-links-or-images).

[Flaticon's free licence](https://media.flaticon.com/license/license.pdf) allows the icon in software,
with credit. It doesn't allow sublicensing it or offering the image for download, so a licence for
Laika's code can't cover the icon. We keep it in the repository anyway, knowing that.

**Revisit** if Flaticon or the author objects.

## Planned

1. **An interactive transcript**, where the user can select and highlight parts of what was said. What
   highlighting should do is still open. The compact rows were chosen with this in mind.
2. **An OpenAI-style chat API**, for API keys and local models. Much later.

## Possible, not decided

Findings from December 2026, kept for when we come back to them. Nothing here is a decision.

**Laika could give the AI its own tools**, for example to search the transcript or note action items.
Both CLIs support MCP, the standard way to add tools.

- **Claude Code: tried.** Claude in WSL2 called a stand-in tool that ran on Windows and answered from
  it. `--safe-mode`, which Laika uses today, blocks such tools.
- **Antigravity: from its docs only.** Its
  [ACP server](https://antigravity.google/docs/ide/extensions/acp/) lets an app add MCP servers for
  one session, answer permission requests, and choose the model and thinking level. A
  [custom agent](https://antigravity.google/docs/subagents/), which Laika already uses, can also name MCP
  servers.

**A tool for taking screenshots** would let the AI look at the screen when a question needs it. It
could also capture something private that the user never saw being sent, and something said on a call
could prompt it to. So it should be off by default, and show each picture in the chat. A cheaper step is
to tell the AI to ask the user for a screenshot.

Tools that change or send data would need the user's confirmation, for the reason given in
[decision 19](#19-tools-are-off-by-default-and-limited-by-flags).

**Long transcripts could be sent in part.** Postponed, not rejected. Only the first question and a
restart send the whole transcript, so the waste is smaller than it looks: an hour is very roughly
15,000-40,000 tokens (an estimate, not measured). The idea:

- Below a size limit, send everything, as now.
- Above it, send about the last 15 minutes, and put the whole transcript in a file in the AI's folder.
  Large updates would be cut the same way. This needs no tools of our own, but the transcript would be on
  disk until Clear or quitting.
- Tell the AI to read the whole file for summaries and decisions. Searching misses things, because of
  recognition errors, word endings and mixed languages.
- First measure tokens, delay and correct answers with transcripts of one and three hours, and check
  whether Antigravity has a search tool that can be allowed safely.

## Decided against

- **Converting files before the AI gets them.** How a file is read is up to the AI's program, not Laika,
  at least for now. We tried making text copies of PDFs and Office files. For a question about a PDF of
  40 pages, it cut Claude Code from about 89,000 tokens to 6,600, but installing `pdftoppm` is the
  program's own answer to that.
- **Saved server profiles.** One server at a time is enough.
- **Fable in the model list.** It needed extra usage credits on the plan we tested.
