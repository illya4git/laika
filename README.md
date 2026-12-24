# Laika

Laika is an AI meeting assistant for Windows. It transcribes both sides of a call live, with your
microphone as "Me" and everything your PC plays as "Others", and lets you ask Claude about the
meeting while it's running.

It's an early prototype.

## What you need

- **Windows**, with headphones. Without them, your microphone also picks up the other people.
- **A speech-to-text server** with an OpenAI-style `/audio/transcriptions` endpoint, local or
  cloud. Laika is only a client and doesn't include one.
- **[Claude Code](https://code.claude.com)**, signed in, if you want the AI chat.

There are no installers yet, so you [build Laika yourself](docs/development.md).

## Set it up

1. Open **Settings** and enter the server's URL, model and API key. The URL can be a base address
   such as `https://api.openai.com/v1`, or the full endpoint that Azure shows.
2. If the model always detects the language itself, as Parakeet does, tick **Model detects the
   language itself**.
3. For the chat, press **Test Claude Code**. Laika looks for Claude Code in WSL2; if yours is
   installed on Windows, change the command to `claude`.
4. Press **Start**.

The microphone and speaker buttons mute each side. A muted side isn't captured or sent.

## Privacy

- **Audio** goes to the speech-to-text server you chose. This includes everything your PC plays.
- **The transcript** goes to Claude only when you ask a question.
- **Transcripts and chats** are kept in memory and are gone when you close Laika.
- **Settings**, including the API key, are stored unencrypted in
  `%APPDATA%\app.laika.desktop\settings.json`.
- **Tools** are off by default, so Claude can't read files or run commands unless you allow it.

## Documentation

| Document | Read it to find out |
|---|---|
| [Architecture](docs/architecture.md) | How Laika works, and where each part lives in the code |
| [Decisions](docs/decisions.md) | Why it works that way, and what would change our minds |
| [Development](docs/development.md) | How to build, run, test and change it |
