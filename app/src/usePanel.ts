import { useCallback, useEffect, useRef, useState, type CSSProperties } from "react";
import * as api from "./api";
import type { Place } from "./api";

/** How long the panel takes to change size, in milliseconds. */
const DURATION = 240;

/** `extra` is how far the panel has grown upwards for notices. */
type View = { open: boolean; extra: number };

const painted = () =>
  new Promise<void>((done) => requestAnimationFrame(() => requestAnimationFrame(() => done())));

/** Grows the bar into the panel and back. The window itself never changes size. */
export function usePanel(extra: number, onError: (message: string) => void) {
  const [place, setPlace] = useState<Place>();
  const [view, setView] = useState<View>({ open: false, extra: 0 });
  const [moving, setMoving] = useState(false);
  const wanted = useRef(view);
  const shown = useRef(view);
  const busy = useRef(false);

  useEffect(() => {
    api.place().then(setPlace, (e) => onError(String(e)));
  }, [onError]);

  /** Works towards what's wanted, one step at a time. It may change on the way. */
  const settle = useCallback(async () => {
    if (busy.current) return;
    busy.current = true;
    let now: View = shown.current;
    while (now.open !== wanted.current.open || now.extra !== wanted.current.extra) {
      const next = wanted.current;
      try {
        // Rust makes room before the panel grows, and takes it away after it has shrunk.
        const grows = next.open && (!now.open || next.extra > now.extra);
        if (grows) {
          setPlace(await (now.open ? api.setExtra(next.extra) : api.expand(next.extra)));
          // Everything has to be drawn in its new place before it starts to grow.
          await painted();
        }
        if (next.open || now.open) {
          setMoving(true);
          setView(next);
          await new Promise((done) => setTimeout(done, DURATION + 20));
          setMoving(false);
          if (!next.open) await api.collapse();
          else if (!grows) setPlace(await api.setExtra(next.extra));
        }
      } catch (e) {
        onError(String(e));
      }
      now = shown.current = next;
    }
    busy.current = false;
  }, [onError]);

  useEffect(() => {
    wanted.current = { ...wanted.current, extra };
    settle();
  }, [extra, settle]);

  const setPanel = useCallback(
    (open?: boolean) => {
      wanted.current = { ...wanted.current, open: open ?? !wanted.current.open };
      settle();
    },
    [settle],
  );

  const bar = place?.bar;
  const top = (place?.headroom ?? 0) - view.extra;
  const style: CSSProperties = {
    ...(view.open
      ? { left: 0, top, width: "100%", height: `calc(100% - ${top}px)` }
      : { left: bar?.x, top: bar?.y, width: bar?.width, height: bar?.height }),
    transition: moving
      ? ["left", "top", "width", "height"]
          .map((p) => `${p} ${DURATION}ms cubic-bezier(.3,.8,.3,1)`)
          .join()
      : undefined,
  };
  return { place, open: view.open, setPanel, style };
}
