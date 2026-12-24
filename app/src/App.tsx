import { useEffect, useRef, useState } from "react";
import * as api from "./api";
import type { Language, Mode, Settings } from "./api";
import { SettingsDialog } from "./SettingsDialog";
import { Transcript } from "./Transcript";
import { applyPhrase, type Line } from "./lines";

type Status = "idle" | "listening" | "finishing";

export function App() {
  const [settings, setSettings] = useState<Settings>();
  const [status, setStatus] = useState<Status>("idle");
  const [lines, setLines] = useState<Line[]>([]);
  const [error, setError] = useState<string>();
  const [editing, setEditing] = useState(false);
  const session = useRef(0);

  useEffect(() => {
    api.loadSettings().then(setSettings, (e) => setError(String(e)));
  }, []);

  function update(next: Settings) {
    setSettings(next);
    api.saveSettings(next).catch((e) => setError(String(e)));
  }

  async function start(current: Settings) {
    const id = ++session.current;
    setError(undefined);
    setStatus("listening");
    try {
      await api.start(current, (event) => {
        if (event.type === "error") setError(event.message);
        else setLines((old) => applyPhrase(old, id, event));
      });
    } catch (e) {
      setError(String(e));
    }
    setStatus("idle");
  }

  function stop() {
    setStatus("finishing");
    api.stop().catch((e) => setError(String(e)));
  }

  const idle = status === "idle";
  // Parakeet always detects the language itself.
  const ignoresLanguage = settings?.model.toLowerCase().includes("parakeet");

  return (
    <>
      <header>
        {status === "listening" ? (
          <button className="stop" onClick={stop}>
            Stop
          </button>
        ) : (
          <button className="primary" disabled={!settings || !idle} onClick={() => settings && start(settings)}>
            {idle ? "Start" : "Finishing…"}
          </button>
        )}
        {settings && (
          <>
            <label>
              Language
              <select
                value={settings.language}
                disabled={!idle}
                title={ignoresLanguage ? "This model detects the language itself" : undefined}
                onChange={(e) => update({ ...settings, language: e.target.value as Language })}
              >
                <option value="uk">Ukrainian</option>
                <option value="ru">Russian</option>
                <option value="en">English</option>
                <option value="auto">Auto</option>
              </select>
            </label>
            <label>
              Show text
              <select
                value={settings.mode}
                disabled={!idle}
                onChange={(e) => update({ ...settings, mode: e.target.value as Mode })}
              >
                <option value="wordByWord">Word by word</option>
                <option value="phraseByPhrase">Phrase by phrase</option>
              </select>
            </label>
            <span className="spacer" />
            <button disabled={!lines.length || !idle} onClick={() => setLines([])}>
              Clear
            </button>
            <button disabled={!idle} onClick={() => setEditing(true)}>
              Settings
            </button>
          </>
        )}
      </header>
      {ignoresLanguage && settings?.language !== "auto" && (
        <p className="note">Parakeet detects the language itself, so your language choice has no effect.</p>
      )}
      {error && (
        <div className="error" role="alert">
          <span>{error}</span>
          <button onClick={() => setError(undefined)}>Dismiss</button>
        </div>
      )}
      <Transcript lines={lines} listening={status === "listening"} />
      {editing && settings && (
        <SettingsDialog settings={settings} onSave={update} onClose={() => setEditing(false)} />
      )}
    </>
  );
}
