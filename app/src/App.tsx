import { useEffect, useRef, useState } from "react";
import * as api from "./api";
import type { Language, Mode, Settings } from "./api";
import { Chat } from "./Chat";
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
      const language = current.detectsLanguage ? "auto" : current.language;
      await api.start({ ...current, language }, (event) => {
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
  const detected = settings?.detectsLanguage ?? false;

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
                value={detected ? "detected" : settings.language}
                disabled={!idle || detected}
                title={detected ? "You can change this in Settings" : undefined}
                onChange={(e) => update({ ...settings, language: e.target.value as Language })}
              >
                {detected && <option value="detected">Detected by model</option>}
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
      {error && (
        <div className="error" role="alert">
          <span>{error}</span>
          <button onClick={() => setError(undefined)}>Dismiss</button>
        </div>
      )}
      <main>
        <Transcript lines={lines} listening={status === "listening"} />
        {settings && (
          <Chat
            lines={lines}
            settings={settings.chat}
            onModel={(model) => update({ ...settings, chat: { ...settings.chat, model } })}
          />
        )}
      </main>
      {editing && settings && (
        <SettingsDialog settings={settings} onSave={update} onClose={() => setEditing(false)} />
      )}
    </>
  );
}
