import { open } from "@tauri-apps/plugin-dialog";
import { X } from "lucide-react";
import { useRef, useState } from "react";
import { flushSync } from "react-dom";
import { About } from "./About";
import type { ChatSettings, Language, Mode, Provider, Settings, Tools } from "./api";
import { CheckChat } from "./CheckChat";
import { HotkeyField } from "./HotkeyField";
import { providerOptions, providers } from "./providers";
import { button, IconButton, primaryButton, Select } from "./ui";

const windows = navigator.userAgent.includes("Windows");

const languages = [
  ["auto", "Detected by the model"],
  ["uk", "Ukrainian"],
  ["ru", "Russian"],
  ["en", "English"],
] as const;

const modes = [
  ["wordByWord", "Word by word"],
  ["phraseByPhrase", "Phrase by phrase"],
] as const;

const tools = [
  ["none", "None"],
  ["readFiles", "Read the files below"],
  ["all", "All tools"],
] as const;

const tabs = [
  ["window", "Window"],
  ["speech", "Speech"],
  ["chat", "AI chat"],
  ["about", "About"],
] as const;

type Tab = (typeof tabs)[number][0];

type Props = {
  settings: Settings;
  onOpacity: (opacity: number) => void;
  onSave: (settings: Settings) => void;
  onClose: () => void;
};

/** Takes the place of the transcript and chat while it's open. */
export function SettingsView({ settings, onOpacity, onSave, onClose }: Props) {
  const [draft, setDraft] = useState(settings);
  const [tab, setTab] = useState<Tab>("window");
  const tabList = useRef<HTMLDivElement>(null);
  const set = (change: Partial<Settings>) => setDraft((old) => ({ ...old, ...change }));

  const text = (key: "baseUrl" | "model" | "apiKey") => ({
    className: "field",
    value: draft[key],
    spellCheck: false,
    autoComplete: "off",
    onChange: (e: React.ChangeEvent<HTMLInputElement>) => set({ [key]: e.target.value.trim() }),
  });

  const chat = draft.chat;
  const { name, program } = providers[chat.provider];
  const { command, model } = chat[chat.provider];
  const setChat = (change: Partial<ChatSettings>) =>
    setDraft((old) => ({ ...old, chat: { ...old.chat, ...change } }));

  async function addContext(directory: boolean) {
    const picked = await open({ directory, multiple: true });
    if (picked) setChat({ context: [...new Set([...chat.context, ...picked])] });
  }

  const panel = (id: Tab) => ({
    id: `panel-${id}`,
    role: "tabpanel",
    "aria-labelledby": `tab-${id}`,
    "data-tab": id,
    hidden: tab !== id,
    className: "min-h-0 flex-1 overflow-y-auto px-4 py-3",
  });

  function moveTab(e: React.KeyboardEvent) {
    const step = { ArrowLeft: -1, ArrowRight: 1 }[e.key];
    if (!step) return;
    const next = (tabs.findIndex(([id]) => id === tab) + step + tabs.length) % tabs.length;
    setTab(tabs[next][0]);
    tabList.current?.querySelectorAll("button")[next].focus();
  }

  return (
    <form
      noValidate
      className="settings flex min-h-0 flex-1 flex-col"
      aria-label="Settings"
      onSubmit={(e) => {
        e.preventDefault();
        // The browser can't point at a field in a hidden tab, so show that tab first.
        const invalid = e.currentTarget.querySelector<HTMLInputElement>("input:invalid");
        if (!invalid) return onSave(draft);
        flushSync(() => setTab(invalid.closest<HTMLElement>("[data-tab]")!.dataset.tab as Tab));
        invalid.reportValidity();
      }}
    >
      <div
        ref={tabList}
        role="tablist"
        aria-label="Settings"
        className="flex shrink-0 gap-1 border-b border-line px-2.5 pt-2"
        onKeyDown={moveTab}
      >
        {tabs.map(([id, name]) => (
          <button
            key={id}
            type="button"
            role="tab"
            id={`tab-${id}`}
            aria-controls={`panel-${id}`}
            aria-selected={tab === id}
            tabIndex={tab === id ? 0 : -1}
            className={`-mb-px border-b-2 px-3 py-1.5 ${tab === id ? "border-accent" : "border-transparent text-dim hover:text-ink"}`}
            onClick={() => setTab(id)}
          >
            {name}
          </button>
        ))}
      </div>
      <div {...panel("window")}>
        <label>
          Background opacity: {draft.opacity}%
          <input
            type="range"
            min={30}
            max={100}
            className="accent-accent"
            value={draft.opacity}
            onChange={(e) => {
              set({ opacity: e.target.valueAsNumber });
              onOpacity(e.target.valueAsNumber);
            }}
          />
        </label>
        {windows ? (
          <label className="check">
            <input
              type="checkbox"
              className="accent-accent"
              checked={draft.hideFromCapture}
              onChange={(e) => set({ hideFromCapture: e.target.checked })}
            />
            Hide from screenshots and screen sharing
            <small>File pickers opened from Settings still show.</small>
          </label>
        ) : (
          <p className="mb-3.5 text-warn">
            On Linux, Laika can't hide from screenshots and screen sharing. Others can see it when
            you share your screen.
          </p>
        )}
        <hr />
        <label>
          Hotkey to open and close the panel
          <HotkeyField value={draft.hotkey} onChange={(hotkey) => set({ hotkey })} />
          <small>Click here and press the keys. Backspace turns it off.</small>
        </label>
      </div>
      <div {...panel("speech")}>
        <label>
          URL
          <input type="url" required {...text("baseUrl")} />
          <small>
            The server's OpenAI-style address, such as https://example.com/v1, or its full
            transcription endpoint.
          </small>
        </label>
        <label>
          API key
          <input type="password" {...text("apiKey")} />
          <small>Leave empty if the server doesn't need one. It's stored unencrypted on this PC.</small>
        </label>
        <label>
          Model
          <input type="text" {...text("model")} />
          <small>The name your server uses for it. Needed for transcription.</small>
        </label>
        <hr />
        <label>
          Language
          <Select
            className="field"
            options={languages}
            value={draft.language}
            onChange={(e) => set({ language: e.target.value as Language })}
          />
          <small>Choosing one is usually more reliable, but some models ignore it.</small>
        </label>
        <label>
          Show text
          <Select
            className="field"
            options={modes}
            value={draft.mode}
            onChange={(e) => set({ mode: e.target.value as Mode })}
          />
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
              className="field"
              defaultValue={draft.refreshMs / 1000}
              onChange={(e) => {
                const seconds = e.target.valueAsNumber;
                if (seconds) set({ refreshMs: Math.round(seconds * 1000) });
              }}
            />
            <small>Higher values send fewer requests, which helps slow servers and lowers cloud costs.</small>
          </label>
        )}
      </div>
      <div {...panel("chat")}>
        <label>
          Prompt
          <textarea
            rows={5}
            className="field resize-y"
            value={chat.prompt}
            onChange={(e) => setChat({ prompt: e.target.value })}
          />
          <small>Instructions for the whole chat, sent as {name}'s system prompt.</small>
        </label>
        <label>
          Tools
          <Select
            className="field"
            options={tools}
            value={chat.tools}
            onChange={(e) => setChat({ tools: e.target.value as Tools })}
          />
          {chat.tools === "all" && (
            <small className="text-warn!">
              {name} can run commands and change files on this PC. Something said on a call could trick
              it into doing so.
            </small>
          )}
        </label>
        {chat.tools !== "none" && (
          <div className="mb-3.5 grid gap-1.5">
            Context files and folders
            {chat.context.length > 0 && (
              <ul>
                {chat.context.map((path) => (
                  <li key={path} className="flex items-center justify-between gap-2">
                    <span className="wrap-anywhere">{path}</span>
                    <IconButton
                      icon={X}
                      label={`Remove ${path}`}
                      onClick={() => setChat({ context: chat.context.filter((p) => p !== path) })}
                    />
                  </li>
                ))}
              </ul>
            )}
            <div className="flex gap-2">
              <button type="button" className={button} onClick={() => addContext(false)}>
                Add files
              </button>
              <button type="button" className={button} onClick={() => addContext(true)}>
                Add folder
              </button>
            </div>
          </div>
        )}
        <hr />
        <label>
          Provider
          <Select
            className="field"
            options={providerOptions}
            value={chat.provider}
            onChange={(e) => setChat({ provider: e.target.value as Provider })}
          />
          {chat.provider === "antigravity" && (
            <small>
              Antigravity saves chats on this PC. Unless you turn off telemetry in its settings, Google
              may use them to improve its products, and its staff may read them.
            </small>
          )}
        </label>
        <label>
          {program} command
          <input
            type="text"
            required
            spellCheck={false}
            className="field"
            value={command}
            onChange={(e) =>
              setChat({ [chat.provider]: { ...chat[chat.provider], command: e.target.value } })
            }
          />
          <small>
            Uses the account you're signed in to in {program}. If it isn't found, enter its full path,
            in quotes if it contains spaces.
          </small>
        </label>
        {/* A new command or model needs a new test. */}
        <CheckChat key={`${chat.provider}\n${command}\n${model}`} settings={chat} />
      </div>
      <div {...panel("about")}>
        <About />
      </div>
      <div className="flex justify-end gap-2 border-t border-line px-4 py-2.5">
        <button type="button" className={button} onClick={onClose}>
          Cancel
        </button>
        <button type="submit" className={primaryButton}>
          Save
        </button>
      </div>
    </form>
  );
}
