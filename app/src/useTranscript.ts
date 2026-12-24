import { useCallback, useRef, useState } from "react";
import * as api from "./api";
import type { Settings, Speaker } from "./api";
import { applyPhrase, type Line } from "./lines";

/** Runs the two audio streams and collects what they hear. */
export function useTranscript(onError: (message: string) => void) {
  const [on, setOn] = useState<Record<Speaker, boolean>>({ me: false, others: false });
  const [lines, setLines] = useState<Line[]>([]);
  const streams = useRef(0);
  const latest = useRef<Partial<Record<Speaker, number>>>({});
  const forgotten = useRef(0);

  const listen = useCallback(
    (settings: Settings, speaker: Speaker, epoch: number) => {
      const stream = { id: ++streams.current, startedAt: Date.now(), epoch };
      latest.current[speaker] = stream.id;
      setOn((old) => ({ ...old, [speaker]: true }));
      api
        .listen(settings, speaker, (event) => {
          if (event.type === "error") onError(event.message);
          else if (epoch >= forgotten.current)
            setLines((old) => applyPhrase(old, stream, event));
        })
        .catch((e) => {
          onError(String(e));
          if (latest.current[speaker] === stream.id)
            setOn((old) => ({ ...old, [speaker]: false }));
        });
    },
    [onError],
  );

  const mute = useCallback(
    (speaker: Speaker) => {
      setOn((old) => ({ ...old, [speaker]: false }));
      api.mute(speaker).catch((e) => onError(String(e)));
    },
    [onError],
  );

  /** Drops everything from before `epoch`, including words still on their way. */
  const forget = useCallback((epoch: number) => {
    forgotten.current = epoch;
    setLines((old) => old.filter((line) => line.epoch >= epoch));
  }, []);

  return { on, lines, listen, mute, forget };
}
