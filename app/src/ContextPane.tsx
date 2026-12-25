import { ChevronDown, FileText, Trash2 } from "lucide-react";
import type { ContextFile, Provider } from "./api";
import { providers } from "./providers";
import { button, IconButton } from "./ui";

type Props = {
  id: string;
  files: ContextFile[];
  /** Copying large files takes a moment. */
  adding: boolean;
  provider: Provider;
  onAdd: () => void;
  onRemove: (names: string[]) => void;
  onClose: () => void;
};

/** Opens above the question field. */
export function ContextPane({ id, files, adding, provider, onAdd, onRemove, onClose }: Props) {
  return (
    <section
      id={id}
      aria-label="Context"
      className="mx-2.5 mb-2 flex max-h-56 shrink-0 flex-col overflow-hidden rounded-xl border border-line bg-menu"
      onKeyDown={(e) => e.key === "Escape" && onClose()}
    >
      <div className="flex shrink-0 items-center gap-2 border-b border-line bg-white/5 pr-1 pl-3">
        <h2 className="flex-1 font-semibold">Context</h2>
        <IconButton icon={ChevronDown} label="Close the context" onClick={onClose} />
      </div>
      {files.length === 0 ? (
        <p className="px-3 pt-2.5 text-dim">
          Add documents that help answer your questions. {providers[provider].name} gets copies, which
          stay after Clear and are deleted when Laika quits.
        </p>
      ) : (
        <ul className="min-h-0 overflow-y-auto py-1 pr-1 pl-3" aria-label="Added files">
          {files.map((file) => (
            <li key={file.name} className="flex items-center gap-2">
              <FileText size={16} strokeWidth={1.8} aria-hidden className="shrink-0 text-dim" />
              <span className="flex-1 wrap-anywhere">{file.name}</span>
              <IconButton
                icon={Trash2}
                className="text-dim enabled:hover:text-ink"
                label={`Remove ${file.name}`}
                onClick={() => onRemove([file.name])}
              />
            </li>
          ))}
        </ul>
      )}
      <div className="flex shrink-0 gap-2 px-3 pt-1.5 pb-2.5">
        <button type="button" className={button} disabled={adding} onClick={onAdd}>
          {adding ? "Adding…" : "Add files"}
        </button>
        {files.length > 1 && (
          <button
            type="button"
            className={button}
            onClick={() => onRemove(files.map((f) => f.name))}
          >
            Remove all
          </button>
        )}
      </div>
    </section>
  );
}
