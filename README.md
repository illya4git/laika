# Laika

Laika is an AI meeting assistant for Windows and Linux. It transcribes both sides of a call live,
with your microphone as "Me" and everything your PC plays as "Others", and lets you ask Claude about
the meeting while it's running.

It's an early prototype.

## What you need

- **Windows or Linux.** On Linux, it's been tried on Debian 13 with KDE Plasma. GNOME should work
  too, but nobody has tried it yet.
- **Headphones.** Without them, your microphone also picks up the other people.
- **A speech-to-text server** with an OpenAI-style `/audio/transcriptions` endpoint, local or
  cloud. Laika is only a client and doesn't include one.
- **[Claude Code](https://code.claude.com)**, signed in, if you want the AI chat. On Windows, use the
  native installer: the npm version doesn't work with Laika.

There are no downloads yet, so you [build Laika yourself](docs/development.md). On Debian, that gives
you a `.deb` package to install.

## Set it up

1. Open **Settings** and enter the server's URL, model and API key. The URL can be a base address
   such as `https://api.openai.com/v1`, or the full endpoint that Azure shows.
2. If the model always detects the language itself, as Parakeet does, tick **Model detects the
   language itself**.
3. For the chat, press **Test Claude Code**. If Claude Code isn't found, enter its full path as the
   command. If it's installed in WSL2 instead of Windows, use this command:

   ```text
   wsl.exe -e bash -lc 'exec claude "$@"' claude
   ```

4. Press **Start**.

The microphone and speaker buttons mute each side. A muted side isn't captured or sent.

## Privacy

- **Audio** goes to the speech-to-text server you chose. This includes everything your PC plays.
- **The transcript** goes to Claude only when you ask a question.
- **Transcripts and chats** are kept in memory and are gone when you close Laika.
- **Settings**, including the API key, are stored unencrypted in `settings.json`, in
  `%APPDATA%\app.laika.desktop` on Windows and `~/.config/app.laika.desktop` on Linux.
- **Tools** are off by default, so Claude can't read files or run commands unless you allow it.

## Documentation

| Document | Read it to find out |
|---|---|
| [Architecture](docs/architecture.md) | How Laika works, and where each part lives in the code |
| [Decisions](docs/decisions.md) | Why it works that way, and what would change our minds |
| [Development](docs/development.md) | How to build, run, test and change it |
