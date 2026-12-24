import { clock, type Line } from "./lines";

export type Message = {
  question: string;
  /** How often the transcript had been cleared when this was asked. */
  cleared: number;
  answer: string;
  /** What Claude is doing, shown until the next text arrives. */
  tool?: string;
  state: "running" | "done" | "stopped" | "failed";
  error?: string;
};

/** The text of each line as the chat last saw it. */
export type Sent = Map<string, string>;

const textOf = (line: Line) => `${line.stable} ${line.tentative}`.trim();

const dateAndTime = (date: Date) =>
  date.toLocaleString("en-GB", { dateStyle: "full", timeStyle: "short" });

function transcript(lines: Line[]) {
  let session: number | undefined;
  return lines
    .map((line) => {
      const { id, startedAt } = line.session;
      const header = id === session ? "" : `Recording started ${dateAndTime(startedAt)}\n`;
      session = id;
      const time = new Date(startedAt.getTime() + line.startMs).toLocaleTimeString("en-GB");
      const speaker = line.speaker === "me" ? "Me" : "Others";
      return `${header}[${clock(line.startMs)} | ${time}] ${speaker}: ${textOf(line)}`;
    })
    .join("\n");
}

/**
 * Builds what to send for a question. A fresh chat gets everything, including
 * earlier questions and answers. Later messages only carry what changed.
 */
export function buildMessage(
  question: string,
  lines: Line[],
  earlier: Message[],
  sent: Sent,
  fresh: boolean,
): { text: string; sent: Sent } {
  const changed = fresh ? lines : lines.filter((line) => sent.get(line.key) !== textOf(line));
  const parts: string[] = [];
  const history = fresh ? earlier.filter((m) => m.answer) : [];
  if (history.length) {
    const turns = history.map((m) => `User: ${m.question}\nAssistant: ${m.answer}`);
    parts.push(`<previous_chat>\n${turns.join("\n\n")}\n</previous_chat>`);
  }
  if (changed.length) {
    const tag = fresh ? "transcript" : "transcript_update";
    parts.push(`<${tag}>\n${transcript(changed)}\n</${tag}>`);
  } else if (fresh) {
    parts.push("<transcript>\n(nothing yet)\n</transcript>");
  }
  parts.push(`<now>${dateAndTime(new Date())}</now>`, question);
  return {
    text: parts.join("\n\n"),
    sent: new Map([...(fresh ? [] : sent), ...changed.map((l) => [l.key, textOf(l)] as const)]),
  };
}
