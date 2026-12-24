import { useCallback, useRef, useState } from "react";
import * as api from "./api";
import type { ChatSettings, ContextFile } from "./api";
import { buildMessage, nothingSent, type Message, type Sent } from "./chat-message";
import type { Line } from "./lines";

/** Holds the conversation with the AI. */
export function useChat() {
  const [messages, setMessages] = useState<Message[]>([]);
  const ids = useRef(0);
  // The running conversation: what it was started with and what it has seen.
  const live = useRef<{ key: string; sent: Sent }>(undefined);

  /** `lines` and `earlier` are what's still visible since `shownFrom`. */
  async function ask(
    question: string,
    settings: ChatSettings,
    lines: Line[],
    files: ContextFile[],
    earlier: Message[],
    epoch: number,
    shownFrom: number,
  ) {
    // Changed settings, a cleared transcript or a removed file need a new process, because the
    // old one can't change or forget. It then gets everything still relevant.
    const key = JSON.stringify([settings, shownFrom]);
    const sentFiles = [...(live.current?.sent.files.keys() ?? [])];
    const removed = sentFiles.some((name) => !files.some((f) => f.name === name));
    const fresh = live.current?.key !== key || removed;
    const { text, sent } = buildMessage(
      question,
      lines,
      files,
      earlier,
      live.current?.sent ?? nothingSent,
      fresh,
    );
    const id = ++ids.current;
    const change = (next: (message: Message) => Partial<Message>) =>
      setMessages((old) => old.map((m) => (m.id === id ? { ...m, ...next(m) } : m)));
    setMessages((old) => [...old, { id, question, epoch, answer: "", state: "running" }]);
    try {
      await api.ask(settings, text, fresh, (event) =>
        change((m) =>
          event.type === "text"
            ? { answer: m.answer + event.text, tool: undefined }
            : { tool: event.name },
        ),
      );
      live.current = { key, sent };
      change(() => ({ state: "done", tool: undefined }));
    } catch (e) {
      live.current = undefined;
      const stopped = e === "stopped";
      change(() => ({
        state: stopped ? "stopped" : "failed",
        error: stopped ? undefined : String(e),
        tool: undefined,
      }));
    }
  }

  /** Drops everything from before `epoch`. */
  const forget = useCallback(
    (epoch: number) => setMessages((old) => old.filter((m) => m.epoch >= epoch)),
    [],
  );

  return { messages, ask, forget };
}
