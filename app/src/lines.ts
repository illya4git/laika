import type { PhraseEvent } from "./api";

/** One recording, from Start to Stop. */
export type Session = { id: number; startedAt: Date };

export type Line = PhraseEvent & { key: string; session: Session };

export function clock(ms: number) {
  const seconds = Math.floor(ms / 1000);
  return `${Math.floor(seconds / 60)}:${String(seconds % 60).padStart(2, "0")}`;
}

/** Adds or replaces a phrase, keeping lines in the order they were spoken. */
export function applyPhrase(lines: Line[], session: Session, event: PhraseEvent): Line[] {
  const key = `${session.id}-${event.speaker}-${event.phrase}`;
  const others = lines.filter((line) => line.key !== key);
  // The engine sends an empty finished phrase when nothing was said after all.
  if (event.done && !event.stable) return others;

  const line = { ...event, key, session };
  const after = others.findIndex(
    (o) =>
      o.session.id > session.id ||
      (o.session.id === session.id && o.startMs > event.startMs),
  );
  if (after === -1) return [...others, line];
  return [...others.slice(0, after), line, ...others.slice(after)];
}
