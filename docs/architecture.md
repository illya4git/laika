# Architecture

How Laika works today. For the reasons behind it, see [Decisions](decisions.md).

## Overview

```text
 System audio                       core (Rust, no window needed)
┌───────────────┐   samples   ┌──────────────────────────────────────┐   HTTP   ┌────────────┐
│ microphone  ──┼────────────▶│ live engine "Me"      ┐              │◀────────▶│ speech-to- │
│ PC audio    ──┼────────────▶│ live engine "Others"  ┘ stt client   │          │ text server│
└───────────────┘             └──────────────────┬───────────────────┘          └────────────┘
 app/src-tauri/audio                             │ phrase events
                                                 ▼
                              ┌──────────────────────────────────────┐
                              │ React UI: transcript │ chat          │
                              └──────────────────────┴───────┬───────┘
                                                             │ question + transcript
                                                             ▼
                              ┌──────────────────────────────────────┐  stdin/  ┌────────────┐
                              │ core: chat                           │◀────────▶│ Claude Code│
                              └──────────────────────────────────────┘  stdout  │ or agy     │
                                                                                └────────────┘
```

Laika is only a client. The speech-to-text server, Claude Code and Antigravity CLI (`agy`) are
separate programs that the user provides.

## Where things live

| Path | Responsibility |
|---|---|
| `core/src/stt.rs` | Sends audio to the speech-to-text server |
| `core/src/phrases.rs` | Splits audio into phrases with voice activity detection |
| `core/src/agreement.rs` | Decides which words of an unfinished phrase are settled |
| `core/src/live.rs` | Runs one audio stream: ties the three files above together |
| `core/src/chat/mod.rs` | Runs the chosen AI program and streams its answers |
| `core/src/chat/claude.rs`, `antigravity.rs` | What differs between them: options, messages and the login check |
| `core/src/files.rs` | Keeps copies of the context files and attachments that the user gives the AI |
| `app/src-tauri/src/audio/mod.rs` | Captures the microphone and PC audio: retries and silence |
| `app/src-tauri/src/audio/windows.rs`, `linux.rs` | Open and read the devices on each system |
| `app/src-tauri/src/overlay/mod.rs` | The floating window: its place on the screen, opening and closing, and the hotkeys |
| `app/src-tauri/src/screenshot.rs` | Takes a picture of the screen, on Windows |
| `app/src-tauri/src/overlay/windows.rs`, `linux.rs` | Cut the window down to the bar on each system |
| `app/src-tauri/src/settings.rs` | Loads and saves settings, and holds their defaults |
| `app/src-tauri/src/main.rs` | The commands that the UI can call |
| `app/src-tauri/tauri.conf.json` | The window and packaging. `tauri.linux.conf.json` overrides it on Linux. |
| `app/src-tauri/laika.desktop` | Template for the Linux menu entry |
| `app/src/api.ts` | The UI's typed side of those commands |
| `app/src/lines.ts` | Keeps transcript lines in spoken order |
| `app/src/chat-message.ts` | Builds the text sent to the AI for each question |
| `app/src/providers.ts` | The names, models and effort levels of each provider |
| `app/src/usePanel.ts` | Animates between the bar and the panel |
| `app/src/useTranscript.ts`, `useChat.ts`, `useFiles.ts`, `useAttachments.ts` | Hold the transcript, the chat, the context files and the attachments of the next question |
| `app/src/App.tsx` | Ties these together: Clear, Undo, Settings and Quit |
| `app/src/*.tsx` | The parts of the window |
| `scripts/licenses.mjs` | Collects the licences shown in Settings > About, with each UI build |
| `app/src/styles.css` | Tailwind's theme, and the styles that classes can't express |

Two boundaries matter:

- **`core` never depends on Tauri or on one system.** That keeps it testable without a window and
  usable from the command-line examples.
- **Transcripts live in the UI.** Rust streams phrase events and keeps no history.

## Live transcription

Each side of the call has its own capture thread and its own live engine. They share nothing but
the server and the settings. A side runs from unmuting to muting, and both start muted. There is no
separate Start or Stop.

### 1. Capture

Laika asks the system for mono 16 kHz audio from the default microphone and the default output:

| System | API | PC audio comes from |
|---|---|---|
| Windows | WASAPI | the output device in loopback mode |
| Linux | PulseAudio, which PipeWire also provides | the output's monitor source |

- Windows sends no data while nothing plays. After 200 ms, the gap is filled with silence, so
  phrases still end and times stay right.
- On Linux, a monitor source is never used as the microphone. Some servers offer one when there's no
  microphone.
- The default device is checked every 2 seconds, and capture reopens if it changed.
- Muting closes the device and ends the stream. Its last phrase is still transcribed.

### 2. Phrases

`phrases.rs` runs a local speech detector on 16 ms frames. Silence never reaches the server.

| Rule | Value |
|---|---|
| Pause that ends a phrase | 600 ms |
| Longest phrase, then split at the quietest point of its last 3 s | 15 s |
| Least speech worth sending | 160 ms |
| Audio kept from before the speech | 320 ms |

### 3. Passes

Speech-to-text models don't stream over this API, so `live.rs` sends the current phrase again as it
grows:

- **First pass:** after 1.5 s of audio.
- **Refresh:** after each further second, by default.
- **Final pass:** when the phrase ends. Its text replaces everything shown so far.

"Phrase by phrase" mode sends only the final pass.

A stream never has two requests running at once, so a slow server refreshes less often instead of
falling behind. Finished phrases go first and stay in order. When a phrase ends, a pass still
running for it is dropped.

### 4. Settled words

`agreement.rs` compares each pass with the one before. A word is settled once both agree on it and
on every word before it, ignoring punctuation and capitals. Settled words don't change until the
final pass.

### Events

`Event::Phrase` carries the speaker, phrase number, times, `stable` and `tentative` text, and
`done`. Each event replaces earlier ones with the same speaker and number. A `done` event without
text means that the phrase should be removed.

Errors from unfinished passes are ignored, because a later pass covers the same audio. If the final
pass fails, the words already shown stay and an `Event::Error` is sent.

### Speech-to-text requests

A `multipart/form-data` POST with `file` (WAV), `model`, `response_format=json` and, unless the
language is automatic, `language`. The key is sent as a bearer token. Only `text` is read from the
answer.

If the URL already ends in `/audio/transcriptions`, it's used as is. Otherwise that path is added.
A query string is kept in both cases.

## AI chat

The user picks a provider in Settings: Claude Code or Antigravity CLI. `core/src/chat` starts one
process of it per conversation in non-interactive mode. It exchanges JSON lines with it over stdin and
stdout, and streams the answer to the UI. Both work the same way except where noted.

The command, model and effort are kept per provider. The prompt, the tools setting
and the context files are shared.

### What the AI receives

The system prompt is set when the process starts:

1. the user's prompt from Settings
2. a fixed note (`FORMAT_NOTE`) that explains the message format and says to treat transcripts and
   files as data
3. the folder with the context files and attachments

Each question is one message, built in `chat-message.ts`:

```text
<previous_chat> … </previous_chat>      only when a process has to be restarted

<transcript>                            everything, or <transcript_update> with only the
Thursday, 24 December 2026              new and changed lines in a running conversation
[15:30:02] Me: …
</transcript>

<files>                                 names of the context files, or <files_update> with only
plan.pdf                                new ones and newer copies
</files>

<now>Thursday, …</now>

<attachments>                           files attached to this question
attachments/image.png
</attachments>

The question
```

Each line has the time of day it was said. The question can be missing if there are attachments. In
`<previous_chat>`, each question names its attachments, so a new process can still open them.

### Quick prompts

Buttons above the question field send a prompt from Settings as a question, with the waiting
attachments. The draft stays. Each can have a hotkey, which also opens the panel. While a screenshot or
file is still being attached, the prompt waits for it. While an answer is being written, the buttons are
off and the hotkeys only open the panel.

### When a new process starts

The UI starts a new process, and sends the whole transcript again, after any of these:

| Event | Earlier questions and answers |
|---|---|
| Stop, or an error | sent again |
| A change of provider, model, effort or other chat settings | sent again |
| Removing a context file that the AI was told about | sent again |
| Clear | removed |
| Undo, if something was asked after Clear | sent again |

Stop works by ending the process.

### Context files

The folder button next to the paperclip opens the Context pane, where the user adds and removes files
for the whole session. Rust copies them into Laika's own folder, `chat` in the app's local data folder, and the AI runs there. Both
programs can read the folder they run in without asking, so no rules are needed for single files.

- Two files with the same name get different ones, such as `notes (2).txt`. Adding the same file again
  updates its copy.
- The folder is emptied when Laika starts and quits. Clear leaves the files.
- Files are passed on as they are. Which types can be read is up to the AI's program, which tells the
  user if it can't. Both read text, PDFs and images. Antigravity also read a Word file.

### Attachments

The paperclip opens a file picker, and pasting into the question field attaches pictures and copied
files. If the clipboard also has text, only the text is pasted. Attachments belong to one question.

- The UI reads the file and sends its bytes to `attach` right away. Rust saves them in `attachments`,
  inside the folder where the AI runs, and returns the path. Removing one before sending deletes it.
- **Screenshots, on Windows:** the camera button or a second hotkey takes a picture of the whole screen
  that the mouse is on, and attaches it like any other file. It's named after the time. The hotkey
  leaves the panel as it is.
- Pictures are shown as thumbnails, from the UI's own copy in memory.
- After Clear, once Undo is gone, the copies are deleted with the messages. Unsent ones stay.

### Claude Code's flags

| Purpose | Flags |
|---|---|
| Leave out the user's coding setup | `--safe-mode`, `--strict-mcp-config` |
| Don't save the conversation | `--no-session-persistence` |
| Only read the added files | `--tools Read,Grep,Glob`, `--setting-sources ""` |
| All tools | `--tools default`, `--permission-mode auto` |

The default command is `claude` on Windows. On Linux it goes through a login shell. If the user enters
a command that starts with `wsl`, the folder's Windows path is translated to a WSL one.

### Antigravity's options

| Purpose | Options |
|---|---|
| Set the prompt | `--agent laika`, an agent file that Laika writes before each start |
| Leave out the default prompt, tools and the user's rules | `excludeDefaultComponents` in that file |
| Limit permissions for this process | `--settings` with a JSON object |
| Only read the added files | `read_file` in the file, and rules that deny everything else |
| All tools | file, command and web search tools in the file, and `--mode auto` |

The agent file is in `.agents/agents`, next to the added files. The default command is `agy`, started the same way as `claude`.

When Antigravity isn't allowed to use a tool, it ends the answer there and reports success. If nothing
was written by then, Laika shows an error.

### Test the provider

`check` runs `claude auth status` or `agy login --status`, which are free, and then asks one tiny
question. Only a real answer proves that the login, the plan and the model all work. It runs in another
folder, `check`, so it doesn't disturb a conversation. Antigravity doesn't say which plan it uses.

## Window

There is one window with two states. The **bar** holds the mute buttons and a button to open. It grows
into the **panel**, where the same row stays at the bottom, and the transcript and chat appear above
it. Settings take their place while open, in five tabs: Window, Speech, AI chat, Prompts and
About.

- **The window never changes size**, even if it's higher than the screen. Windows would limit it, so
  Laika sets the size in a way that skips the limit. It has room for the panel and 240 pixels above it. Everything
  around the bar or panel is cut off, so clicks there reach the apps below. Windows uses a window region, and Linux an input shape.
- **Opening:** Rust moves the window so that the panel fits on the screen, and returns where the bar
  is now inside it. The UI draws the bar there, then animates it to full size.
- **Closing:** the UI animates first, and then Rust cuts the window.
- **Notices**, such as errors, Undo and the question before quitting, appear at the top. The panel
  grows upwards by their height, so nothing else moves. If the screen ends there, the window moves
  down until they're gone.
- **Before a file picker opens**, a notice warns that others can see it, if Laika is hidden from
  capture. That's only possible on Windows.
- **While collapsed, the hidden content is `inert`.** Otherwise it would cover the bar's buttons.
- **Only one Laika runs at a time.** Starting it again opens the panel of the one that's running.
- **Position:** the bar starts at the bottom centre. Its last place is saved in `position.json`, next
  to the settings, and ignored if that screen is gone.

| | Windows | Linux |
|---|---|---|
| Hidden from screenshots and screen sharing | yes, from Windows 10 2004 | no |
| Kept out of the taskbar and Alt+Tab | yes, as a tool window | asks the desktop to |
| Screenshots for the AI | yes | no |
| Placing, on top, hotkey | yes | through XWayland |

### Clear and Undo

Lines and messages are tagged with an **epoch**, which goes up with each Clear. Only those since the
last Clear are shown. Older ones are deleted 6 seconds later, and until then Undo shows them again.
Clear also restarts the running streams, so that a phrase in progress doesn't carry over, and stops
an answer in progress.

## UI and commands

| Command | Notes |
|---|---|
| `load_settings`, `save_settings` | Missing fields fall back to defaults, so old files keep working |
| `listen` | Transcribes one side. Streams events, and returns only after `mute` or another `listen` for that side, once the last words are in |
| `mute` | Ends one side |
| `ask` | Streams the answer, and returns when it's complete |
| `stop_chat`, `check_chat` | |
| `add_file`, `remove_file`, `list_files` | Return all files that are there afterwards |
| `attach`, `detach` | Save and delete a question's file. `attach` takes the bytes as the request body and the name in a header. |
| `place`, `expand`, `collapse` | Say where the bar is inside the window, and open or close the panel |
| `set_extra` | Changes the room for notices above the panel |
| `drag`, `quit` | `quit` also saves the bar's position |
| `screenshot` | Returns a PNG as bytes. The UI then sends it to `attach`. |
| `set_hotkeys`, `set_hidden_from_capture` | Called at the start and when the setting changes. Each hotkey has an action, which the UI gets in the `hotkey` event. Hotkeys are also off while the user records a new one. |

Answers are rendered as Markdown without links or images.

## Known limits

- Without headphones, the other people also appear under "Me".
- A pause in the middle of a sentence can split it into two phrases.
- The first words of a phrase can briefly appear in the wrong language.
- Some models invent a word from a breath or a click.
- There's no length limit on what goes to the AI, so long meetings use more of the user's plan.
- A stopped answer is passed on to the next process as if it were complete.
- Laika remembers one server at a time.
- On Windows, only Claude Code in WSL2 has been tested, not the native one that's now the default.
  Antigravity has been tried on Linux, and started through `wsl.exe`, but not from the app on Windows.
- Antigravity saves its chats on disk, and Laika leaves them there.
- The user's global Antigravity hooks also run for Laika's chats.
- Antigravity can also read files in the system's temporary folder.
- Claude Code needs `pdftoppm`, from `poppler-utils`, to read a long PDF page by page. Without it, it
  loads the PDF whole, which uses much more of the user's plan, or may miss pages.
- On Linux, the overlay window has only been type-checked, never run. Before it, Laika had been tried
  on Debian 13 with KDE Plasma on Wayland, not on GNOME or with plain PulseAudio.
- The windows for choosing files aren't hidden from screen sharing. Laika only warns about it.
- If Laika isn't hidden from capture, it's in its own screenshots.
- After the screenshot hotkey, nothing shows that it worked until the panel is open.
- Attachments pass through memory, so very large files are better added as context.
- Pasting attachments has only been tested in Chromium, not in the app. On Linux, copied files may be
  pasted as text.
- The panel's size is fixed.
- A few libraries don't ship their licence text, so About shows only the licence's name and a link.
  `npm run licenses -- --verbose` lists them.
