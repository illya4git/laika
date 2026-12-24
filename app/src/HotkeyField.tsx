const modifiers = ["Control", "Shift", "Alt", "Meta", "AltGraph"];

/** Turns "Ctrl+Alt+KeyL" into "Ctrl+Alt+L". */
const readable = (hotkey: string) => hotkey.replace(/\+(Key|Digit)/, "+");

type Props = { value: string; onChange: (hotkey: string) => void };

/** Records the keys pressed while it's focused. */
export function HotkeyField({ value, onChange }: Props) {
  return (
    <input
      type="text"
      readOnly
      className="field"
      value={readable(value)}
      placeholder="None"
      onKeyDown={(e) => {
        if (e.key === "Tab" || e.key === "Escape" || e.key === "Enter") return;
        e.preventDefault();
        if (e.key === "Backspace" || e.key === "Delete") return onChange("");
        // Without a modifier, the key would stop working in every other app.
        const functionKey = /^F\d+$/.test(e.code);
        if (modifiers.includes(e.key) || !(e.ctrlKey || e.altKey || e.metaKey || functionKey)) return;
        const held = [
          e.ctrlKey && "Ctrl",
          e.altKey && "Alt",
          e.shiftKey && "Shift",
          e.metaKey && "Super",
        ];
        onChange([...held.filter(Boolean), e.code].join("+"));
      }}
    />
  );
}
