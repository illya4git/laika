import { useLayoutEffect, useRef, useState } from "react";
import Markdown from "react-markdown";
import * as api from "./api";
import type { ChatSettings } from "./api";
import { buildMessage, type Message, type Sent } from "./chat-message";
import type { Line } from "./lines";

const models = [
  ["haiku", "Haiku (fastest)"],
  ["sonnet", "Sonnet"],
  ["opus", "Opus"],
  ["fable", "Fable"],
];

type Props = { lines: Line[]; settings: ChatSettings; onModel: (model: string) => void };

export function Chat({ lines, settings, onModel }: Props) {
  const [messages, setMessages] = useState<Message[]>([]);
  const [draft, setDraft] = useState("");
  const box = useRef<HTMLDivElement>(null);
  const following = useRef(true);
  // The running conversation: the settings it started with and what it has seen.
  const live = useRef<{ settings: string; sent: Sent }>(undefined);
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
    // Changed settings need a new process, which then gets the whole story.
    const key = JSON.stringify(settings);
    const fresh = live.current?.settings !== key;
    const { text, sent } = buildMessage(
      question,
      lines,
      messages,
      live.current?.sent ?? new Map(),
      fresh,
    );
    setDraft("");
    following.current = true;
    setMessages([...messages, { question, answer: "", state: "running" }]);
    try {
      await api.ask(settings, text, fresh, (event) =>
        updateLast((m) =>
          event.type === "text"
            ? { answer: m.answer + event.text, tool: undefined }
            : { tool: event.name },
        ),
      );
      live.current = { settings: key, sent };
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
        <div className="row">
          <select
            aria-label="Model"
            value={settings.model}
            disabled={running}
            onChange={(e) => onModel(e.target.value)}
          >
            {models.map(([id, name]) => (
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
          <span className="spacer" />
          {running ? (
            <button type="button" className="stop" onClick={() => api.stopChat()}>
              Stop
            </button>
          ) : (
            <button type="submit" className="primary" disabled={!draft.trim()}>
              Ask
            </button>
          )}
        </div>
      </form>
    </section>
  );
}
