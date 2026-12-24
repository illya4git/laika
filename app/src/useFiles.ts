import { open } from "@tauri-apps/plugin-dialog";
import { useCallback, useEffect, useState } from "react";
import * as api from "./api";
import type { ContextFile } from "./api";

/** The files that the user added for the AI. Rust keeps the copies. */
export function useFiles(onError: (message: string) => void) {
  const [files, setFiles] = useState<ContextFile[]>([]);
  const [adding, setAdding] = useState(false);

  /** One after another, so that one failure doesn't stop the rest. */
  const each = useCallback(
    async (items: string[], action: (item: string) => Promise<ContextFile[]>) => {
      for (const item of items) await action(item).then(setFiles, (e) => onError(String(e)));
    },
    [onError],
  );

  useEffect(() => {
    api.listFiles().then(setFiles, (e) => onError(String(e)));
  }, [onError]);

  const pick = useCallback(async () => {
    try {
      const picked = await open({ multiple: true, title: "Add files for the AI" });
      setAdding(true);
      if (picked) await each(picked, api.addFile);
    } catch (e) {
      onError(String(e));
    } finally {
      setAdding(false);
    }
  }, [each, onError]);

  const remove = useCallback((names: string[]) => each(names, api.removeFile), [each]);

  return { files, adding, pick, remove };
}
