import type { ContextFile } from "./api";
import type { Line } from "./lines";

export type Message = {
  id: number;
  question: string;
  /** Goes up with each Clear, which hides everything older. */
  epoch: number;
  answer: string;
  /** What the AI is doing, shown until the next text arrives. */
  tool?: string;
  state: "running" | "done" | "stopped" | "failed";
  error?: string;
};

/** What the chat has seen: the text of each line, and the version of each file. */
export type Sent = { lines: Map<string, string>; files: Map<string, number> };

export const nothingSent: Sent = { lines: new Map(), files: new Map() };

const textOf = (line: Line) => `${line.stable} ${line.tentative}`.trim();

const dateAndTime = (date: Date) =>
  date.toLocaleString("en-GB", { dateStyle: "full", timeStyle: "short" });

function transcript(lines: Line[]) {
  let day: string | undefined;
  return lines
    .map((line) => {
      const date = new Date(line.at);
      const today = date.toLocaleDateString("en-GB", { dateStyle: "full" });
      const header = today === day ? "" : `${today}\n`;
      day = today;
      const speaker = line.speaker === "me" ? "Me" : "Others";
      return `${header}[${date.toLocaleTimeString("en-GB")}] ${speaker}: ${textOf(line)}`;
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
  files: ContextFile[],
  earlier: Message[],
  sent: Sent,
  fresh: boolean,
): { text: string; sent: Sent } {
  const changed = fresh ? lines : lines.filter((line) => sent.lines.get(line.key) !== textOf(line));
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
  const newFiles = fresh ? files : files.filter((f) => sent.files.get(f.name) !== f.version);
  if (newFiles.length) {
    const tag = fresh ? "files" : "files_update";
    parts.push(`<${tag}>\n${newFiles.map((f) => f.name).join("\n")}\n</${tag}>`);
  }
  parts.push(`<now>${dateAndTime(new Date())}</now>`, question);
  return {
    text: parts.join("\n\n"),
    sent: {
      lines: new Map([
        ...(fresh ? [] : sent.lines),
        ...changed.map((l) => [l.key, textOf(l)] as const),
      ]),
      files: new Map(files.map((f) => [f.name, f.version])),
    },
  };
}
