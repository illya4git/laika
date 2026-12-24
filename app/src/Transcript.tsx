import { useLayoutEffect, useRef } from "react";
import type { Line } from "./lines";

const names = { me: "Me", others: "Others" };

function clock(ms: number) {
  const seconds = Math.floor(ms / 1000);
  return `${Math.floor(seconds / 60)}:${String(seconds % 60).padStart(2, "0")}`;
}

export function Transcript({ lines, listening }: { lines: Line[]; listening: boolean }) {
  const box = useRef<HTMLDivElement>(null);
  const following = useRef(true);

  // Follow new text, unless the user has scrolled up to read.
  useLayoutEffect(() => {
    const el = box.current;
    if (el && following.current) el.scrollTop = el.scrollHeight;
  }, [lines]);

  return (
    <div
      className="transcript"
      ref={box}
      tabIndex={0}
      role="log"
      aria-label="Transcript"
      onScroll={(e) => {
        const el = e.currentTarget;
        following.current = el.scrollHeight - el.scrollTop - el.clientHeight < 40;
      }}
    >
      {lines.length === 0 && (
        <p className="empty">
          {listening
            ? "Listening. Text appears here when someone speaks."
            : "Press Start to transcribe your microphone and everything your PC plays. Nothing is saved."}
        </p>
      )}
      {lines.map((line, i) => {
        const previous = lines[i - 1];
        const newSpeaker =
          previous?.speaker !== line.speaker || previous.session !== line.session;
        return (
          <div key={line.key} className={`line ${line.speaker}`}>
            {newSpeaker && (
              <div className="who">
                {names[line.speaker]} <time>{clock(line.startMs)}</time>
              </div>
            )}
            <p className="bubble">
              {line.stable}
              {line.tentative && <span className="tentative"> {line.tentative}</span>}
            </p>
          </div>
        );
      })}
    </div>
  );
}
