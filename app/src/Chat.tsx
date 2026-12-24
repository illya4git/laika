import { useLayoutEffect, useRef, useState } from "react";
import Markdown from "react-markdown";
import * as api from "./api";
import type { ChatSettings } from "./api";
import { buildMessage, type Message, type Sent } from "./chat-message";
import type { Line } from "./lines";

const models = [
  ["haiku", "Haiku"],
  ["sonnet", "Sonnet"],
  ["opus", "Opus"],
];

const efforts = [
  ["", "Default"],
  ["low", "Low"],
  ["medium", "Medium"],
  ["high", "High"],
  ["xhigh", "Extra high"],
  ["max", "Max"],
];

type Props = {
  lines: Line[];
  cleared: number;
  settings: ChatSettings;
  onChange: (change: Partial<ChatSettings>) => void;
};

const forgotten = <p className="divider">Transcript cleared. Claude no longer sees the chat above.</p>;

export function Chat({ lines, cleared, settings, onChange }: Props) {
  const [messages, setMessages] = useState<Message[]>([]);
  const [draft, setDraft] = useState("");
  const box = useRef<HTMLDivElement>(null);
  const following = useRef(true);
  // The running conversation: what it was started with and what it has seen.
  const live = useRef<{ key: string; sent: Sent }>(undefined);
  const running = messages.at(-1)?.state === "running";

  useLayoutEffect(() => {
    const el = box.current;
    if (el && following.current) el.scrollTop = el.scrollHeight;
  }, [messages]);

  const updateLast = (change: (message: Message) => Partial<Message>) =>
    setMessages((old) => old.map((m, i) => (i === old.length - 1 ? { ...m, ...change(m) } : m)));

  async function ask() {
    const question = draft.trim();
    if (!question || running) return;
    // Changed settings or a cleared transcript need a new process, because the
    // old one can't change or forget. It then gets everything still relevant.
    const key = JSON.stringify([settings, cleared]);
    const fresh = live.current?.key !== key;
    const { text, sent } = buildMessage(
      question,
      lines,
      messages.filter((m) => m.cleared === cleared),
      live.current?.sent ?? new Map(),
      fresh,
    );
    setDraft("");
    following.current = true;
    setMessages([...messages, { question, cleared, answer: "", state: "running" }]);
    try {
      await api.ask(settings, text, fresh, (event) =>
        updateLast((m) =>
          event.type === "text"
            ? { answer: m.answer + event.text, tool: undefined }
            : { tool: event.name },
        ),
      );
      live.current = { key, sent };
      updateLast(() => ({ state: "done", tool: undefined }));
    } catch (e) {
      live.current = undefined;
      const stopped = e === "stopped";
      updateLast(() => ({
        state: stopped ? "stopped" : "failed",
        error: stopped ? undefined : String(e),
        tool: undefined,
      }));
    }
  }

  return (
    <section className="chat" aria-label="AI chat">
      <div
        className="messages"
        ref={box}
        tabIndex={0}
        role="log"
        aria-label="Chat"
        onScroll={(e) => {
          const el = e.currentTarget;
          following.current = el.scrollHeight - el.scrollTop - el.clientHeight < 40;
        }}
      >
        {messages.length === 0 && (
          <p className="empty">
            Ask about the meeting, even while it's running. The transcript goes to Claude only when
            you ask.
          </p>
        )}
        {messages.map((m, i) => (
          <div key={i} style={{ display: "contents" }}>
            {i > 0 && messages[i - 1].cleared !== m.cleared && forgotten}
            <div className="question">{m.question}</div>
            <div className="answer">
              {/* Links and images stay out: the answer may be shaped by what was said on a call. */}
              <Markdown disallowedElements={["a", "img"]} unwrapDisallowed>
                {m.answer}
              </Markdown>
              {m.state === "running" && (m.tool || !m.answer) && (
                <p className="status">{m.tool ? `Using ${m.tool}…` : "Thinking…"}</p>
              )}
              {m.state === "stopped" && <p className="status">Stopped</p>}
              {m.error && (
                <p className="failed" role="alert">
                  {m.error}
                </p>
              )}
            </div>
          </div>
        ))}
        {messages.length > 0 && messages.at(-1)?.cleared !== cleared && forgotten}
      </div>
      <form
        className="ask"
        onSubmit={(e) => {
          e.preventDefault();
          ask();
        }}
      >
        <textarea
          rows={2}
          aria-label="Question"
          placeholder="Ask about the meeting"
          value={draft}
          onChange={(e) => setDraft(e.target.value)}
          onKeyDown={(e) => {
            if (e.key === "Enter" && !e.shiftKey && !e.nativeEvent.isComposing) {
              e.preventDefault();
              ask();
            }
          }}
        />
        {running ? (
          <button type="button" className="stop" onClick={() => api.stopChat()}>
            Stop
          </button>
        ) : (
          <button type="submit" className="primary" disabled={!draft.trim()}>
            Ask
          </button>
        )}
        <div className="row">
          <select
            aria-label="Model"
            title="Model"
            value={settings.model}
            disabled={running}
            onChange={(e) => onChange({ model: e.target.value })}
          >
            {models.map(([id, name]) => (
              <option key={id} value={id}>
                {name}
              </option>
            ))}
          </select>
          <select
            aria-label="Effort"
            title="Effort: higher levels think longer and use more of your plan"
            value={settings.effort}
            disabled={running}
            onChange={(e) => onChange({ effort: e.target.value })}
          >
            {efforts.map(([id, name]) => (
              <option key={id} value={id}>
                {name}
              </option>
            ))}
          </select>
          <button
            type="button"
            disabled={running || messages.length === 0}
            onClick={() => {
              live.current = undefined;
              setMessages([]);
            }}
          >
            New chat
          </button>
        </div>
      </form>
    </section>
  );
}
