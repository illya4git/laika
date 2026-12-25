import { FileText, X } from "lucide-react";
import { useState } from "react";
import { nameOf, type Attachment } from "./useAttachments";

type Props = {
  attachments: Attachment[];
  className?: string;
  /** Without it, they can't be removed. */
  onRemove?: (attachment: Attachment) => void;
};

/** Equal squares: pictures fill theirs, and other files have an icon. */
export function Attachments({ attachments, className = "", onRemove }: Props) {
  if (!attachments.length) return null;
  return (
    <ul className={`flex flex-wrap gap-1.5 ${className}`} aria-label="Attachments">
      {attachments.map((a) => (
        <li
          key={a.path}
          title={nameOf(a)}
          className="relative size-[76px] overflow-hidden rounded-lg border border-line bg-white/5"
        >
          <Content attachment={a} />
          {onRemove && (
            <button
              type="button"
              aria-label={`Remove ${nameOf(a)}`}
              title="Remove"
              className="absolute top-0.5 right-0.5 grid size-5 place-items-center rounded-full bg-menu/90 hover:bg-black"
              onClick={() => onRemove(a)}
            >
              <X size={13} aria-hidden />
            </button>
          )}
        </li>
      ))}
    </ul>
  );
}

function Content({ attachment }: { attachment: Attachment }) {
  // Some picture formats can't be shown here, though the AI may still read them.
  const [broken, setBroken] = useState(false);
  const name = nameOf(attachment);
  if (attachment.preview && !broken) {
    return (
      <>
        <img
          src={attachment.preview}
          alt=""
          draggable={false}
          className="size-full object-cover"
          onError={() => setBroken(true)}
        />
        {/* The gradient keeps the name readable on white screenshots. */}
        <span className="absolute inset-x-0 bottom-0 truncate bg-linear-to-t from-black/85 to-transparent px-1 pt-4 pb-1 text-center text-[10px] text-white text-shadow-lg">
          {name}
        </span>
      </>
    );
  }
  return (
    <span className="flex size-full flex-col items-center justify-center gap-1 px-1.5">
      <FileText size={24} strokeWidth={1.6} aria-hidden className="shrink-0 text-dim" />
      <span className="line-clamp-2 text-center text-[11px] leading-tight wrap-anywhere">
        {name}
      </span>
    </span>
  );
}
