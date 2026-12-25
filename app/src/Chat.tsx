import { ArrowUp, Camera, Folder, Paperclip, Square } from "lucide-react";
import { useEffect, useId, useLayoutEffect, useRef, useState } from "react";
import Markdown from "react-markdown";
import { onScreenshotHotkey, stopChat, type ChatSettings, type ContextFile, type ProgramSettings } from "./api";
import { Attachments } from "./Attachments";
import type { Message } from "./chat-message";
import { ContextPane } from "./ContextPane";
import { windows } from "./platform";
import { effortOptions, providers } from "./providers";
import { IconButton, Select } from "./ui";
import { useAttachments, type Attachment } from "./useAttachments";

type Props = {
  messages: Message[];
  settings: ChatSettings;
  files: ContextFile[];
  addingFiles: boolean;
  /** Whether the user can see the chat. The question field is focused when that starts. */
  visible: boolean;
  onAsk: (question: string, attachments: Attachment[]) => void;
  /** Runs the action that opens a file picker, maybe after a warning. */
  onPick: (open: () => void) => void;
  onError: (message: string) => void;
  onAddFiles: () => void;
  onRemoveFiles: (names: string[]) => void;
  onChange: (change: Partial<ChatSettings>) => void;
};

export function Chat({
  messages,
  settings,
  files,
  addingFiles,
  visible,
  onAsk,
  onPick,
  onError,
  onAddFiles,
  onRemoveFiles,
  onChange,
}: Props) {
  const [showContext, setShowContext] = useState(false);
  const contextButton = useRef<HTMLButtonElement>(null);
  const contextId = useId();
  const [draft, setDraft] = useState("");
  const { attachments, attaching, add, capture, remove, release } = useAttachments(onError);
  const picker = useRef<HTMLInputElement>(null);
  const box = useRef<HTMLDivElement>(null);
  const field = useRef<HTMLTextAreaElement>(null);
  const following = useRef(true);
  const running = messages.at(-1)?.state === "running";
  const ready = !running && !attaching && (draft.trim() !== "" || attachments.length > 0);
  const { provider } = settings;
  const { model, effort } = settings[provider];
  const change = (next: Partial<ProgramSettings>) =>
    onChange({ [provider]: { ...settings[provider], ...next } });

  function changeModel(model: string) {
    const offered = effortOptions(provider, model).some(([id]) => id === effort);
    change({ model, effort: offered ? effort : "" });
  }

  useLayoutEffect(() => {
    const el = box.current;
    if (el && following.current) el.scrollTop = el.scrollHeight;
  }, [messages, attachments, showContext]);

  useEffect(() => {
    if (visible) field.current?.focus();
  }, [visible]);

  // Also while the panel is closed.
  useEffect(() => {
    const stop = onScreenshotHotkey(() => void capture());
    return () => void stop.then((stop) => stop());
  }, [capture]);

  function ask() {
    const question = draft.trim();
    if (!ready) return;
    setDraft("");
    release();
    following.current = true;
    onAsk(question, attachments);
  }

  function attach(files: File[]) {
    void add(files);
    field.current?.focus();
  }

  return (
    <section className="flex min-h-0 flex-1 flex-col" aria-label="AI chat">
      <div
        ref={box}
        tabIndex={0}
        role="log"
        aria-label="Chat"
        className="flex min-h-0 flex-1 flex-col gap-2.5 overflow-y-auto px-4 py-3 select-text"
        onScroll={(e) => {
          const el = e.currentTarget;
          following.current = el.scrollHeight - el.scrollTop - el.clientHeight < 40;
        }}
      >
        {messages.length === 0 && (
          <p className="text-dim">
            Ask about the meeting, even while it's running. The transcript goes to{" "}
            {providers[provider].name} only when you ask.
          </p>
        )}
        {messages.map((m) => (
          <div key={m.id} className="contents">
            <Attachments attachments={m.attachments} className="max-w-[85%] justify-end self-end" />
            {m.question && (
              <div className="max-w-[85%] self-end rounded-xl bg-accent/20 px-3 py-1.5 wrap-anywhere whitespace-pre-wrap">
                {m.question}
              </div>
            )}
            <div className="answer">
              {/* Links and images stay out: the answer may be shaped by what was said on a call. */}
              <Markdown disallowedElements={["a", "img"]} unwrapDisallowed>
                {m.answer}
              </Markdown>
              {m.state === "running" && (m.tool || !m.answer) && (
                <p className="text-dim">{m.tool ? `Using ${m.tool}…` : "Thinking…"}</p>
              )}
              {m.state === "stopped" && <p className="text-dim">Stopped</p>}
              {m.error && (
                <p className="text-danger first-letter:uppercase" role="alert">
                  {m.error}
                </p>
              )}
            </div>
          </div>
        ))}
      </div>
      {showContext && (
        <ContextPane
          id={contextId}
          files={files}
          adding={addingFiles}
          provider={provider}
          onAdd={onAddFiles}
          onRemove={onRemoveFiles}
          onClose={() => {
            setShowContext(false);
            contextButton.current?.focus();
          }}
        />
      )}
      <form
        className="mx-2.5 rounded-xl border border-line bg-white/5 p-1.5 focus-within:border-accent/60"
        onSubmit={(e) => {
          e.preventDefault();
          ask();
        }}
      >
        <Attachments
          attachments={attachments}
          className="max-h-32 overflow-y-auto px-1 pt-0.5 pb-1"
          onRemove={(attachment) => {
            remove(attachment);
            field.current?.focus();
          }}
        />
        <textarea
          ref={field}
          rows={2}
          aria-label="Question"
          placeholder="Ask about the meeting"
          className="block w-full resize-none px-2 py-1 outline-none placeholder:text-dim"
          value={draft}
          onChange={(e) => setDraft(e.target.value)}
          onPaste={(e) => {
            const files = [...e.clipboardData.files];
            // Word and Excel add a picture of the copied text, which isn't what the user wants.
            if (!files.length || e.clipboardData.getData("text/plain")) return;
            e.preventDefault();
            attach(files);
          }}
          onKeyDown={(e) => {
            if (e.key === "Enter" && !e.shiftKey && !e.nativeEvent.isComposing) {
              e.preventDefault();
              ask();
            }
          }}
        />
        <div className="flex items-center gap-1">
          <Select
            aria-label="Model"
            title="Model"
            options={providers[provider].models}
            value={model}
            disabled={running}
            onChange={(e) => changeModel(e.target.value)}
          />
          <Select
            aria-label="Effort"
            title="Effort: higher levels think longer and use more of your plan"
            options={effortOptions(provider, model)}
            value={effort}
            disabled={running}
            onChange={(e) => change({ effort: e.target.value })}
          />
          <span className="flex-1" />
          <input
            ref={picker}
            type="file"
            multiple
            hidden
            onChange={(e) => {
              attach([...(e.target.files ?? [])]);
              // So that picking the same file again counts as a change.
              e.target.value = "";
            }}
          />
          {windows && (
            <IconButton
              icon={Camera}
              label="Attach a screenshot"
              onClick={() => {
                void capture();
                field.current?.focus();
              }}
            />
          )}
          <IconButton
            icon={Paperclip}
            label="Attach files"
            onClick={() => onPick(() => picker.current?.click())}
          />
          <IconButton
            ref={contextButton}
            icon={Folder}
            label="Context"
            aria-expanded={showContext}
            aria-controls={showContext ? contextId : undefined}
            className={showContext ? "bg-white/10" : ""}
            onClick={() => setShowContext(!showContext)}
          />
          {running ? (
            <IconButton icon={Square} label="Stop the answer" onClick={() => stopChat()} />
          ) : (
            <IconButton
              icon={ArrowUp}
              label="Ask"
              type="submit"
              disabled={!ready}
              className="bg-accent text-black enabled:hover:bg-accent enabled:hover:brightness-110"
            />
          )}
        </div>
      </form>
    </section>
  );
}
