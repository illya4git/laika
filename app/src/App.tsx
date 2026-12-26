import { useCallback, useEffect, useLayoutEffect, useRef, useState, type ReactNode } from "react";
import * as api from "./api";
import type { Settings, Speaker } from "./api";
import { AppRow } from "./AppRow";
import { Chat } from "./Chat";
import { windows } from "./platform";
import { SettingsView } from "./SettingsView";
import { Transcript } from "./Transcript";
import { button, primaryButton } from "./ui";
import { useChat } from "./useChat";
import { useFiles } from "./useFiles";
import { usePanel } from "./usePanel";
import { useTranscript } from "./useTranscript";

const speakers = ["me", "others"] as const;
const UNDO_MS = 6000;

/** What running streams depend on. */
const streamSettings = (s: Settings) =>
  JSON.stringify([s.baseUrl, s.model, s.apiKey, s.language, s.mode, s.refreshMs]);

const hotkeysOf = (s: Settings): api.Hotkey[] => [
  { keys: s.hotkey, action: "panel" },
  { keys: windows ? s.screenshotHotkey : "", action: "screenshot" },
  ...s.quickPrompts.map((p, i) => ({ keys: p.hotkey, action: `prompt ${i}` as const })),
];

function Notice({ children, alert }: { children: ReactNode; alert?: boolean }) {
  return (
    <div
      role={alert ? "alert" : "status"}
      className="mx-2.5 mt-2.5 flex shrink-0 items-center gap-2 rounded-lg border border-line bg-menu px-3 py-2 wrap-anywhere"
    >
      {children}
    </div>
  );
}

export function App() {
  const [settings, setSettings] = useState<Settings>();
  const [error, setError] = useState<string>();
  const [editing, setEditing] = useState(false);
  const [opacity, setOpacity] = useState<number>();
  const [recordingHotkey, setRecordingHotkey] = useState(false);
  const [quitting, setQuitting] = useState(false);
  // Opens a file picker, once the user has seen that others may see it.
  const [picking, setPicking] = useState<() => void>();
  // The transcript's share of the panel, in percent.
  const [share, setShare] = useState(28);
  const rows = useRef<HTMLDivElement>(null);
  // Everything is tagged with the current epoch, and Clear hides older ones. Until `undo` runs
  // out, they're only hidden.
  const [epoch, setEpoch] = useState({ current: 0, shownFrom: 0 });
  const [undo, setUndo] = useState<number>();

  const notices = useRef<HTMLDivElement>(null);
  const [noticeHeight, setNoticeHeight] = useState(0);
  const { place, open, setPanel, style } = usePanel(noticeHeight, setError);
  const transcript = useTranscript(setError);
  const chat = useChat();
  const context = useFiles(setError);
  const lines = transcript.lines.filter((l) => l.epoch >= epoch.shownFrom);
  const messages = chat.messages.filter((m) => m.epoch >= epoch.shownFrom);
  const { on, listen, forget: forgetLines } = transcript;
  const { forget: forgetMessages } = chat;

  const report = useCallback((action: Promise<unknown>) => {
    action.catch((e) => setError(String(e)));
  }, []);

  useEffect(() => {
    // Nothing is captured until the user asks, even if the UI was reloaded.
    speakers.forEach((speaker) => report(api.mute(speaker)));
    api.loadSettings().then(setSettings, (e) => setError(String(e)));
  }, [report]);

  // The panel grows by the height of its notices, so they don't squeeze anything else.
  useLayoutEffect(() => {
    const el = notices.current;
    if (!el) return;
    const observer = new ResizeObserver(() => setNoticeHeight(el.offsetHeight));
    observer.observe(el);
    return () => observer.disconnect();
  }, []);

  // As text, so that other changes to the settings don't register them again.
  const hotkeys = settings && JSON.stringify(recordingHotkey ? [] : hotkeysOf(settings));
  useEffect(() => {
    if (hotkeys) report(api.setHotkeys(JSON.parse(hotkeys)));
  }, [hotkeys, report]);

  const hidden = settings?.hideFromCapture;
  useEffect(() => {
    if (hidden !== undefined) report(api.setHiddenFromCapture(hidden));
  }, [hidden, report]);

  useEffect(() => {
    const stops = [
      api.onHotkey((action) => action === "panel" && setPanel()),
      api.onStartedAgain(() => setPanel(true)),
    ];
    return () => stops.forEach((stop) => void stop.then((stop) => stop()));
  }, [setPanel]);

  useEffect(() => {
    if (undo === undefined) return;
    const timer = setTimeout(() => {
      setUndo(undefined);
      forgetLines(epoch.shownFrom);
      forgetMessages(epoch.shownFrom);
    }, UNDO_MS);
    return () => clearTimeout(timer);
  }, [undo, epoch, forgetLines, forgetMessages]);

  function save(next: Settings) {
    if (settings && streamSettings(next) !== streamSettings(settings)) {
      for (const speaker of speakers) if (on[speaker]) listen(next, speaker, epoch.current);
    }
    setSettings(next);
    report(api.saveSettings(next));
  }

  function toggleStream(speaker: Speaker) {
    if (on[speaker]) return transcript.mute(speaker);
    if (settings && !settings.model) {
      setError("Enter the speech-to-text server and model in Settings first.");
      setPanel(true);
      return;
    }
    setError(undefined);
    if (settings) listen(settings, speaker, epoch.current);
  }

  function clear() {
    const next = epoch.current + 1;
    setEpoch({ current: next, shownFrom: next });
    setUndo(epoch.shownFrom);
    if (messages.at(-1)?.state === "running") report(api.stopChat());
    // New streams, so that a phrase in progress doesn't carry over.
    for (const speaker of speakers) if (settings && on[speaker]) listen(settings, speaker, next);
  }

  /** Pickers are the system's own windows, which Laika can't hide. */
  function pick(open: () => void) {
    if (windows && settings?.hideFromCapture) setPicking(() => open);
    else open();
  }

  function closeSettings() {
    setEditing(false);
    setOpacity(undefined);
  }

  const something = lines.length > 0 || messages.length > 0;

  return (
    <div
      className="fixed flex flex-col justify-end overflow-hidden rounded-2xl border border-line"
      style={{
        ...style,
        visibility: place ? undefined : "hidden",
        backgroundColor: `rgb(18 20 26 / ${opacity ?? settings?.opacity ?? 78}%)`,
      }}
    >
      {/* Inert while closed: it's still there, and would take the bar's clicks. The size is fixed, so
          the panel uncovers it from the bottom as it grows, and nothing inside moves. */}
      <div
        inert={!open}
        className={`w-[458px] shrink-0 transition-opacity duration-150 ${open ? "" : "opacity-0"}`}
      >
        <div ref={notices} className="overflow-y-auto" style={{ maxHeight: place?.headroom }}>
          {error && (
            <Notice alert>
              <span className="flex-1 text-danger first-letter:uppercase">{error}</span>
              <button type="button" className={button} onClick={() => setError(undefined)}>
                Dismiss
              </button>
            </Notice>
          )}
          {quitting && (
            <Notice>
              <span className="flex-1">Quit? The transcript and chat will be lost.</span>
              <button type="button" className={button} onClick={() => setQuitting(false)}>
                Cancel
              </button>
              <button type="button" className={primaryButton} onClick={() => report(api.quit())}>
                Quit
              </button>
            </Notice>
          )}
          {picking && (
            <Notice alert>
              <span className="flex-1">
                Others can see the file window if you're sharing your screen.
              </span>
              <button type="button" className={button} onClick={() => setPicking(undefined)}>
                Cancel
              </button>
              <button
                type="button"
                className={primaryButton}
                onClick={() => {
                  setPicking(undefined);
                  picking();
                }}
              >
                Open anyway
              </button>
            </Notice>
          )}
          {undo !== undefined && (
            <Notice>
              <span className="flex-1">Transcript and chat cleared.</span>
              <button
                type="button"
                className={button}
                onClick={() => {
                  setEpoch({ ...epoch, shownFrom: undo });
                  setUndo(undefined);
                }}
              >
                Undo
              </button>
            </Notice>
          )}
        </div>
        <div className="flex h-[592px] flex-col">
          {editing && settings && (
            <SettingsView
              settings={settings}
              onOpacity={setOpacity}
              onRecordingHotkey={setRecordingHotkey}
              onSave={(next) => {
                save(next);
                closeSettings();
              }}
              onClose={closeSettings}
            />
          )}
          <div ref={rows} className={`min-h-0 flex-1 flex-col ${editing ? "hidden" : "flex"}`}>
            <div className="shrink-0" style={{ height: `${share}%` }}>
              <Transcript lines={lines} listening={on.me || on.others} />
            </div>
            <div
              role="separator"
              aria-label="Transcript height"
              aria-orientation="horizontal"
              aria-valuenow={Math.round(share)}
              aria-valuemin={12}
              aria-valuemax={65}
              tabIndex={0}
              className="group -my-1 shrink-0 cursor-row-resize touch-none py-1"
              onPointerDown={(e) => e.currentTarget.setPointerCapture(e.pointerId)}
              onPointerMove={(e) => {
                const box = rows.current?.getBoundingClientRect();
                if (!box || !e.currentTarget.hasPointerCapture(e.pointerId)) return;
                const next = ((e.clientY - box.top) / box.height) * 100;
                setShare(Math.min(65, Math.max(12, next)));
              }}
              onKeyDown={(e) => {
                const step = { ArrowUp: -4, ArrowDown: 4 }[e.key];
                if (step) setShare(Math.min(65, Math.max(12, share + step)));
              }}
            >
              <div className="h-px bg-line group-hover:bg-accent" />
            </div>
            {settings && (
              <Chat
                messages={messages}
                settings={settings.chat}
                quickPrompts={settings.quickPrompts}
                files={context.files}
                addingFiles={context.adding}
                visible={open && !editing}
                onAsk={(question, attachments) =>
                  chat.ask(
                    question,
                    attachments,
                    settings.chat,
                    lines,
                    context.files,
                    messages,
                    epoch.current,
                    epoch.shownFrom,
                  )
                }
                onOpen={() => setPanel(true)}
                onPick={pick}
                onError={setError}
                onAddFiles={() => pick(context.pick)}
                onRemoveFiles={context.remove}
                onChange={(change) => save({ ...settings, chat: { ...settings.chat, ...change } })}
              />
            )}
          </div>
        </div>
      </div>
      <AppRow
        open={open}
        on={on}
        problem={error !== undefined}
        settingsOpen={editing}
        canClear={something}
        disabled={!settings}
        onStream={toggleStream}
        onClear={clear}
        onSettings={() => (editing ? closeSettings() : setEditing(true))}
        onQuit={() => (something ? setQuitting(true) : report(api.quit()))}
        onToggle={() => setPanel()}
      />
    </div>
  );
}
