import { useEffect, useRef, useState } from "react";
import type { Settings } from "./api";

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

  return (
    <dialog ref={dialog} onClose={onClose} aria-labelledby="settings-title">
      <form method="dialog" onSubmit={() => onSave(draft)}>
        <h2 id="settings-title">Speech-to-text server</h2>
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
