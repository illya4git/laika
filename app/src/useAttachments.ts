import { useCallback, useState } from "react";
import * as api from "./api";

/** A file that belongs to one question. Rust keeps the copy that the AI reads. */
export type Attachment = {
  /** Inside the AI's folder, such as `attachments/image.png`. */
  path: string;
  /** The address of a picture, for its thumbnail. */
  preview?: string;
};

export const nameOf = ({ path }: Attachment) => path.slice(path.indexOf("/") + 1);

/** Deletes the copies. What can't be deleted now goes when Laika quits. */
export function discard(attachments: Attachment[]) {
  for (const { path, preview } of attachments) {
    if (preview) URL.revokeObjectURL(preview);
    api.detach(path).catch(() => {});
  }
}

/** The attachments of the question that the user is writing. */
export function useAttachments(onError: (message: string) => void) {
  const [attachments, setAttachments] = useState<Attachment[]>([]);
  const [pending, setPending] = useState(0);

  const add = useCallback(
    async (files: File[]) => {
      setPending((n) => n + 1);
      // One after another, so that one failure doesn't stop the rest.
      for (const file of files) {
        try {
          const contents = await file.arrayBuffer().catch(() => {
            throw `can't read ${file.name}. Folders can't be attached`;
          });
          const path = await api.attach(file.name, contents);
          const preview = file.type.startsWith("image/")
            ? URL.createObjectURL(new Blob([contents], { type: file.type }))
            : undefined;
          setAttachments((old) => [...old, { path, preview }]);
        } catch (e) {
          onError(String(e));
        }
      }
      setPending((n) => n - 1);
    },
    [onError],
  );

  /** Takes a picture of the screen. */
  const capture = useCallback(async () => {
    setPending((n) => n + 1);
    try {
      const picture = await api.screenshot();
      // Short enough to fit on the thumbnail, and it tells the AI when it was taken.
      const time = new Date().toLocaleTimeString("en-GB").replaceAll(":", "-");
      await add([new File([picture], `${time}.png`, { type: "image/png" })]);
    } catch (e) {
      onError(String(e));
    }
    setPending((n) => n - 1);
  }, [add, onError]);

  function remove(attachment: Attachment) {
    setAttachments((old) => old.filter((a) => a !== attachment));
    discard([attachment]);
  }

  /** Once sent, they belong to the message. */
  const release = () => setAttachments([]);

  return { attachments, attaching: pending > 0, add, capture, remove, release };
}
