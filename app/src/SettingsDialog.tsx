import { useEffect, useRef, useState } from "react";
import { CheckChat } from "./CheckChat";
import { open } from "@tauri-apps/plugin-dialog";
import type { ChatSettings, Mode, Settings, Tools } from "./api";

type Props = { settings: Settings; onSave: (settings: Settings) => void; onClose: () => void };

export function SettingsDialog({ settings, onSave, onClose }: Props) {
  const dialog = useRef<HTMLDialogElement>(null);
  const [draft, setDraft] = useState(settings);
  useEffect(() => dialog.current?.showModal(), []);

  const text = (key: "baseUrl" | "model" | "apiKey") => ({
    value: draft[key],
    spellCheck: false,
    autoComplete: "off",
    onChange: (e: React.ChangeEvent<HTMLInputElement>) =>
      setDraft({ ...draft, [key]: e.target.value.trim() }),
  });

  const chat = draft.chat;
  const setChat = (change: Partial<ChatSettings>) =>
    setDraft((old) => ({ ...old, chat: { ...old.chat, ...change } }));

  async function addContext(directory: boolean) {
    const picked = await open({ directory, multiple: true });
    if (picked) setChat({ context: [...new Set([...chat.context, ...picked])] });
  }

  return (
    <dialog ref={dialog} onClose={onClose} aria-labelledby="settings-title">
      <form method="dialog" onSubmit={() => onSave(draft)}>
        <h1 id="settings-title">Settings</h1>
        <h2>Speech-to-text server</h2>
        <label>
          URL
          <input type="url" required {...text("baseUrl")} />
          <small>
            An OpenAI-style address such as https://api.openai.com/v1, or the full endpoint that Azure
            shows.
          </small>
        </label>
        <label>
          Model
          <input type="text" required {...text("model")} />
        </label>
        <label className="check">
          <input
            type="checkbox"
            checked={draft.detectsLanguage}
            onChange={(e) => setDraft({ ...draft, detectsLanguage: e.target.checked })}
          />
          Model detects the language itself
          <small>Turns off the language picker. Tick this for Parakeet models.</small>
        </label>
        <label>
          API key
          <input type="password" {...text("apiKey")} />
          <small>Leave empty if the server doesn't need one. It's stored unencrypted on this PC.</small>
        </label>
        <label>
          Show text
          <select
            value={draft.mode}
            onChange={(e) => setDraft({ ...draft, mode: e.target.value as Mode })}
          >
            <option value="wordByWord">Word by word</option>
            <option value="phraseByPhrase">Phrase by phrase</option>
          </select>
          <small>Phrase by phrase sends one request per phrase, so it's the cheaper choice.</small>
        </label>
        {draft.mode === "wordByWord" && (
          <label>
            Word-by-word refresh, in seconds
            <input
              type="number"
              required
              min={0.5}
              max={10}
              step={0.1}
              defaultValue={draft.refreshMs / 1000}
              onChange={(e) => {
                const seconds = e.target.valueAsNumber;
                if (seconds) setDraft({ ...draft, refreshMs: Math.round(seconds * 1000) });
              }}
            />
            <small>Higher values send fewer requests, which helps slow servers and lowers cloud costs.</small>
          </label>
        )}
        <h2>AI chat</h2>
        <label>
          Prompt
          <textarea rows={5} value={chat.prompt} onChange={(e) => setChat({ prompt: e.target.value })} />
          <small>Instructions for the whole chat, sent as Claude's system prompt.</small>
        </label>
        <label>
          Tools
          <select value={chat.tools} onChange={(e) => setChat({ tools: e.target.value as Tools })}>
            <option value="none">None</option>
            <option value="readFiles">Read the files below</option>
            <option value="all">All tools</option>
          </select>
          {chat.tools === "all" && (
            <small className="warning">
              Claude can run commands and change files on this PC. Something said on a call could
              trick it into doing so.
            </small>
          )}
        </label>
        {chat.tools !== "none" && (
          <div className="context">
            Context files and folders
            {chat.context.length > 0 && (
              <ul>
                {chat.context.map((path) => (
                  <li key={path}>
                    <span>{path}</span>
                    <button
                      type="button"
                      aria-label={`Remove ${path}`}
                      onClick={() => setChat({ context: chat.context.filter((p) => p !== path) })}
                    >
                      Remove
                    </button>
                  </li>
                ))}
              </ul>
            )}
            <div className="row">
              <button type="button" onClick={() => addContext(false)}>
                Add files
              </button>
              <button type="button" onClick={() => addContext(true)}>
                Add folder
              </button>
            </div>
          </div>
        )}
        <label>
          Claude Code command
          <input
            type="text"
            required
            spellCheck={false}
            value={chat.command}
            onChange={(e) => setChat({ command: e.target.value })}
          />
          <small>
            Uses the account you're signed in to in Claude Code. If it isn't found, enter its full
            path, in quotes if it contains spaces.
          </small>
        </label>
        {/* A new command or model needs a new test. */}
        <CheckChat key={`${chat.command}\n${chat.model}`} settings={chat} />
        <div className="actions">
          <button type="button" onClick={() => dialog.current?.close()}>
            Cancel
          </button>
          <button type="submit" className="primary">
            Save
          </button>
        </div>
      </form>
    </dialog>
  );
}
