import { useEffect, useState, type KeyboardEvent } from "react";

const modifiers = ["Control", "Shift", "Alt", "Meta", "AltGraph"];

const numpadSigns: Record<string, string> = {
  Add: "+",
  Subtract: "-",
  Multiply: "*",
  Divide: "/",
  Decimal: ".",
};

/** Turns "Ctrl+Alt+KeyL" into "Ctrl+Alt+L", and "NumpadAdd" into "Numpad +". */
export const readable = (hotkey: string) =>
  hotkey
    .replace(/(^|\+)(Key|Digit)/, "$1")
    .replace(/Numpad(\w+)$/, (_, key: string) => `Numpad ${numpadSigns[key] ?? key}`);

/** Keys that work without a modifier. They then stop working in every other app. */
const alone = /^(F\d+|PrintScreen|Numpad(\d|Add|Subtract|Multiply|Divide|Decimal))$/;

/** The modifiers that are down, such as "Ctrl+Alt+". */
function heldKeys(e: KeyboardEvent) {
  // Windows treats AltGr as Ctrl and Alt, and some layouts turn those two into AltGr.
  const altGr = e.getModifierState("AltGraph");
  const held = [
    (e.ctrlKey || altGr) && "Ctrl+",
    (e.altKey || altGr) && "Alt+",
    e.shiftKey && "Shift+",
    e.metaKey && "Super+",
  ];
  return held.filter(Boolean).join("");
}

type Props = {
  value: string;
  onChange: (hotkey: string) => void;
  /** Hotkeys have to be off meanwhile, or pressing one would run it instead. */
  onRecording: (recording: boolean) => void;
};

/** Records the keys pressed while it's focused. */
export function HotkeyField({ value, onChange, onRecording }: Props) {
  const [focused, setFocused] = useState(false);
  const [held, setHeld] = useState("");
  const [problem, setProblem] = useState<string>();

  // Also ends when the field goes away.
  useEffect(() => {
    if (!focused) return;
    onRecording(true);
    return () => onRecording(false);
  }, [focused, onRecording]);

  function record(e: KeyboardEvent) {
    const held = heldKeys(e);
    setHeld("");
    // The hotkey library would take the E key instead of the numpad's equals sign.
    if (!e.code || e.code === "Unidentified" || e.code === "NumpadEqual") {
      setProblem("Laika can't use that key. Try another one.");
    } else if (/^Numpad(\d|Decimal)$/.test(e.code) && e.key.length > 1) {
      // It's an arrow or similar now, and the hotkey would never fire.
      setProblem("Turn on Num Lock for this key, and don't hold Shift with it.");
    } else if (!alone.test(e.code) && (!held || held === "Shift+")) {
      setProblem("Hold Ctrl, Alt or the Windows key too. Only F keys, the numpad and PrtSc work alone.");
    } else {
      setProblem(undefined);
      onChange(held + e.code);
    }
  }

  return (
    <>
      <input
        type="text"
        readOnly
        className="field"
        value={held ? `${held}…` : readable(value)}
        placeholder={focused ? "Press the keys" : "None"}
        onFocus={() => setFocused(true)}
        onBlur={() => {
          setFocused(false);
          setHeld("");
          setProblem(undefined);
        }}
        onKeyDown={(e) => {
          if (e.key === "Tab" || e.key === "Escape" || e.key === "Enter") return;
          e.preventDefault();
          if (modifiers.includes(e.key)) return setHeld(heldKeys(e));
          if (e.code !== "Backspace" && e.code !== "Delete") return record(e);
          setProblem(undefined);
          setHeld("");
          onChange("");
        }}
        onKeyUp={(e) => {
          // Windows only reports this key when it's released.
          if (e.code === "PrintScreen") record(e);
          else setHeld((old) => (old ? heldKeys(e) : old));
        }}
      />
      {problem && (
        <span role="status" className="text-warn">
          {problem}
        </span>
      )}
    </>
  );
}
