import { ArrowDown, ArrowUp, Trash2 } from "lucide-react";
import type { QuickPrompt } from "./api";
import { HotkeyField } from "./HotkeyField";
import { button, IconButton } from "./ui";

type Props = {
  prompts: QuickPrompt[];
  onChange: (prompts: QuickPrompt[]) => void;
  onRecordingHotkey: (recording: boolean) => void;
};

/** The quick prompts in Settings. */
export function PromptsEditor({ prompts, onChange, onRecordingHotkey }: Props) {
  const edit = (index: number, change: Partial<QuickPrompt>) =>
    onChange(prompts.map((p, i) => (i === index ? { ...p, ...change } : p)));
  const swap = (a: number, b: number) =>
    onChange(prompts.map((p, i) => (i === a ? prompts[b] : i === b ? prompts[a] : p)));

  return (
    <>
      <p className="mb-3 text-dim">
        Buttons above the question field that send a prompt right away. A hotkey also opens Laika.
      </p>
      {prompts.map((p, i) => (
        <fieldset
          key={i}
          aria-label={p.name || "New prompt"}
          className="mb-3 rounded-xl border border-line px-3 pt-2.5"
        >
          <div className="flex items-end gap-1">
            <label className="flex-1">
              Button
              <input
                type="text"
                required
                className="field"
                value={p.name}
                onChange={(e) => edit(i, { name: e.target.value })}
              />
            </label>
            <div className="mb-3 flex">
              <IconButton
                icon={ArrowUp}
                label="Move up"
                disabled={i === 0}
                onClick={() => swap(i, i - 1)}
              />
              <IconButton
                icon={ArrowDown}
                label="Move down"
                disabled={i === prompts.length - 1}
                onClick={() => swap(i, i + 1)}
              />
              <IconButton
                icon={Trash2}
                label={`Remove ${p.name}`}
                onClick={() => onChange(prompts.filter((_, other) => other !== i))}
              />
            </div>
          </div>
          <label>
            Prompt
            <textarea
              rows={3}
              required
              className="field resize-y"
              value={p.prompt}
              onChange={(e) => edit(i, { prompt: e.target.value })}
            />
          </label>
          <label>
            Hotkey
            <HotkeyField
              value={p.hotkey}
              onChange={(hotkey) => edit(i, { hotkey })}
              onRecording={onRecordingHotkey}
            />
          </label>
        </fieldset>
      ))}
      <button
        type="button"
        className={`${button} mb-2`}
        onClick={() => onChange([...prompts, { name: "", prompt: "", hotkey: "" }])}
      >
        Add prompt
      </button>
    </>
  );
}
