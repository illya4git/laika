import type { PhraseEvent } from "./api";

/** One stream's time from unmuting to muting. */
export type Stream = {
  id: number;
  startedAt: number;
  /** Goes up with each Clear, which hides everything older. */
  epoch: number;
};

export type Line = PhraseEvent & {
  key: string;
  epoch: number;
  /** When it was said, in milliseconds since 1970. */
  at: number;
};

/** The time of day, such as 15:30. */
export const clock = (at: number) =>
  new Date(at).toLocaleTimeString("en-GB", { hour: "2-digit", minute: "2-digit" });

/** Adds or replaces a phrase, keeping lines in the order they were spoken. */
export function applyPhrase(lines: Line[], stream: Stream, event: PhraseEvent): Line[] {
  const key = `${stream.id}-${event.phrase}`;
  const others = lines.filter((line) => line.key !== key);
  // The engine sends an empty finished phrase when nothing was said after all.
  if (event.done && !event.stable) return others;

  const line = { ...event, key, epoch: stream.epoch, at: stream.startedAt + event.startMs };
  const after = others.findIndex((o) => o.at > line.at);
  if (after === -1) return [...others, line];
  return [...others.slice(0, after), line, ...others.slice(after)];
}
