import { useLayoutEffect, useRef } from "react";
import { clock, type Line } from "./lines";

const names = { me: "Me", others: "Others" };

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
      ref={box}
      tabIndex={0}
      role="log"
      aria-label="Transcript"
      className="h-full overflow-y-auto px-4 py-3 select-text"
      onScroll={(e) => {
        const el = e.currentTarget;
        following.current = el.scrollHeight - el.scrollTop - el.clientHeight < 40;
      }}
    >
      {lines.length === 0 && (
        <p className="text-dim">
          {listening
            ? "Listening. Text appears here when someone speaks."
            : "Turn on your microphone or the PC's audio below to transcribe it. Laika doesn't save it."}
        </p>
      )}
      {lines.map((line, i) => (
        <div key={line.key} className="grid grid-cols-[3.5rem_1fr] gap-x-2 py-0.5">
          <span
            className={`font-semibold ${line.speaker === "me" ? "text-me" : "text-others"}`}
            title={clock(line.at)}
          >
            {lines[i - 1]?.speaker !== line.speaker && names[line.speaker]}
          </span>
          <p className="wrap-anywhere">
            {line.stable}
            {line.tentative && <span className="text-dim"> {line.tentative}</span>}
          </p>
        </div>
      ))}
    </div>
  );
}
