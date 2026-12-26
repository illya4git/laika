# <img src="app/src-tauri/icons/128x128.png" width="40" alt=""> Laika

Laika is an AI meeting assistant for Windows. It transcribes both sides of a call live,
with your microphone as "Me" and everything your PC plays as "Others", and lets you ask Claude Code or
Antigravity about the meeting while it's running.

It's an early prototype.

![A desktop with a shared table, a call and Laika. Its small bar opens into a panel, and the words of both sides appear as they're spoken. After a click on the camera button and one on Answer, the AI answers the last question with numbers from the table.](docs/images/demo.gif)

*The desktop, the meeting and the answer in this recording are made up.*

## What you need

- **Windows 10 or 11.** Hiding from screen sharing needs Windows 10 version 2004 or later. Laika also
  needs Microsoft's [WebView2](https://developer.microsoft.com/microsoft-edge/webview2/), which is part
  of Windows 11 and already on most Windows 10 PCs.
- **Headphones.** Without them, your microphone also picks up the other people.
- **A speech-to-text server** with an OpenAI-style `/audio/transcriptions` endpoint, local or
  cloud. Laika is only a client and doesn't include one.
- **[Claude Code](https://code.claude.com)** or
  **[Antigravity CLI](https://antigravity.google/docs/cli/install/)**, signed in, if you want the AI
  chat. Use the native installer: npm versions don't work with Laika. To read long PDFs page
  by page, Claude Code also needs `pdftoppm`. In WSL2, that's in Debian's `poppler-utils` package.

## Get it

Download `laika.exe` from the [latest release](https://github.com/illya4git/laika/releases/latest) and
run it. There's nothing to install. To update, quit Laika and replace the file. Your settings stay.

Laika isn't signed, so Windows may warn you the first time. If you trust the download, choose
**More info > Run anyway**. You can also [build it yourself](docs/development.md), on Windows or Linux.

## Set it up

1. Laika opens as a small bar at the bottom of the screen. Drag it anywhere by the dots.
2. Open the panel with the arrows button or `Ctrl+Alt+Space`, and then **Settings**. Enter the server's
   URL, model and API key. The URL can be a base address such as `https://example.com/v1`, or the full
   transcription endpoint.
3. Choose the **Language** if you mostly speak one. Some models ignore this and always detect it.
4. For the chat, choose the **Provider** under **AI chat** and press the **Test** button. If the
   program isn't found, enter its full path as the command. If it's installed in WSL2 instead of
   Windows, use this command:

   ```text
   wsl.exe -e bash -lc 'exec claude "$@"' claude
   ```

   For Antigravity, replace both `claude` with `agy`.

5. Turn on the microphone and speaker buttons to transcribe each side. Both are off when Laika opens.
   A side that's off isn't captured or sent.

6. Ask in the chat, or use the buttons above the question field, such as **Answer** and **Summary**.
   Change them and their hotkeys under **Settings > Prompts**.

Laika isn't in the taskbar or tray. To quit, use the power button in the panel.

## Privacy

**Tell people that you're transcribing them.** Laika doesn't, and in some places the law requires their
consent.

- **Audio** goes to the speech-to-text server you chose. This includes everything your PC plays.
- **The transcript** goes to Claude Code or Antigravity only when you ask a question.
- **Transcripts and chats** are kept in memory and are gone when you close Laika. Antigravity also saves
  its chats on your PC.
- **Google** may use Antigravity chats to improve its products, and its staff may read them, unless you
  turn off telemetry in Antigravity.
- **Settings**, including the API key, are stored unencrypted in `settings.json`, in
  `%APPDATA%\app.laika.desktop`.
- **Screen sharing:** Laika is hidden from screenshots and shared screens, unless you turn
  that off. The window for choosing files can't be hidden, so Laika warns you before opening it.
- **Screenshots** are taken only when you press the camera button or its hotkey. They show
  the whole screen that the mouse is on, and are sent with your next question unless you remove them.
- **Files** that you attach to a question, or add under Context, are copied for the AI. Copies of
  attachments are deleted after Clear, and all others when Laika quits. The AI can't read other files or run commands, unless you allow all tools in Settings.

## Claude and Antigravity

Laika isn't made, endorsed or supported by Anthropic or Google. The chat runs the Claude Code or
Antigravity on your PC, signed in by you, and uses your plan. Laika never handles your password or tokens. Your agreement
with Anthropic or Google applies, and they decide what it allows. If they object to this kind of use, it
could affect your account.

## Documentation

| Document | Read it to find out |
|---|---|
| [Architecture](docs/architecture.md) | How Laika works, and where each part lives in the code |
| [Decisions](docs/decisions.md) | Why it works that way, and what would change our minds |
| [Development](docs/development.md) | How to build, run, test and change it |

## Licence

Laika's code is under the [MIT licence](LICENSE). The app icon isn't: it keeps its author's terms.

## Credits

The app icon is from
[Siberian icons created by Maxim Kulikov - Flaticon](https://www.flaticon.com/free-icons/siberian).
The licences of the libraries that Laika uses are in the app, under **Settings > About**.
