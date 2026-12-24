import { ArrowUp, Paperclip, Square } from "lucide-react";
import { useEffect, useId, useLayoutEffect, useRef, useState } from "react";
import Markdown from "react-markdown";
import { stopChat, type ChatSettings, type ContextFile, type ProgramSettings } from "./api";
import type { Message } from "./chat-message";
import { FilesPane } from "./FilesPane";
import { effortOptions, providers } from "./providers";
import { IconButton, Select } from "./ui";

type Props = {
  messages: Message[];
  settings: ChatSettings;
  files: ContextFile[];
  addingFiles: boolean;
  /** Whether the user can see the chat. The question field is focused when that starts. */
  visible: boolean;
  onAsk: (question: string) => void;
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
  onAddFiles,
  onRemoveFiles,
  onChange,
}: Props) {
  const [showFiles, setShowFiles] = useState(false);
  const filesButton = useRef<HTMLButtonElement>(null);
  const filesId = useId();
  const [draft, setDraft] = useState("");
  const box = useRef<HTMLDivElement>(null);
  const field = useRef<HTMLTextAreaElement>(null);
  const following = useRef(true);
  const running = messages.at(-1)?.state === "running";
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
  }, [messages]);

  useEffect(() => {
    if (visible) field.current?.focus();
  }, [visible]);

  function ask() {
    const question = draft.trim();
    if (!question || running) return;
    setDraft("");
    following.current = true;
    onAsk(question);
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
            <div className="max-w-[85%] self-end rounded-xl bg-accent/20 px-3 py-1.5 wrap-anywhere whitespace-pre-wrap">
              {m.question}
            </div>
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
      {showFiles && (
        <FilesPane
          id={filesId}
          files={files}
          adding={addingFiles}
          provider={provider}
          onAdd={onAddFiles}
          onRemove={onRemoveFiles}
          onClose={() => {
            setShowFiles(false);
            filesButton.current?.focus();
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
        <textarea
          ref={field}
          rows={2}
          aria-label="Question"
          placeholder="Ask about the meeting"
          className="block w-full resize-none px-2 py-1 outline-none placeholder:text-dim"
          value={draft}
          onChange={(e) => setDraft(e.target.value)}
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
          <span className="relative">
            <IconButton
              ref={filesButton}
              icon={Paperclip}
              label={files.length ? `Files for the AI: ${files.length}` : "Files for the AI"}
              aria-expanded={showFiles}
              aria-controls={showFiles ? filesId : undefined}
              className={showFiles ? "bg-white/10" : ""}
              onClick={() => setShowFiles(!showFiles)}
            />
            {files.length > 0 && (
              <span
                aria-hidden
                className="pointer-events-none absolute top-0 right-0 min-w-4 rounded-full bg-accent px-1 text-center text-[10px] leading-4 font-medium text-black"
              >
                {files.length}
              </span>
            )}
          </span>
          {running ? (
            <IconButton icon={Square} label="Stop the answer" onClick={() => stopChat()} />
          ) : (
            <IconButton
              icon={ArrowUp}
              label="Ask"
              type="submit"
              disabled={!draft.trim()}
              className="bg-accent text-black enabled:hover:bg-accent enabled:hover:brightness-110"
            />
          )}
        </div>
      </form>
    </section>
  );
}
