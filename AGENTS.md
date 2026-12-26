# Laika: notes for coding agents

Laika is a meeting assistant for Windows: a Rust library (`core`), and a Tauri app with a
React UI (`app`). Read what your task needs:

- [Architecture](docs/architecture.md): how it works, and which file does what
- [Decisions](docs/decisions.md): why it works that way. Read it before changing an approach.
- [Development](docs/development.md): how to build and test, the checks to run before committing,
  and conventions

Rules that are easy to break:

- Laika is only a client. Don't add code or scripts that install, start or manage a speech-to-text
  server.
- Never handle Claude or Google logins or tokens. Laika only launches the user's own Claude Code or
  Antigravity CLI.
- Never change or delete files that belong to those programs.
- The app runs only on Windows, but it must build from both Linux and Windows.
- Keep `core` free of Tauri and system-specific code.
- Don't start a recording on the user's PC without asking. It opens the real microphone.
- Never commit API keys, recordings or transcripts.
- Update `docs` together with the code.
