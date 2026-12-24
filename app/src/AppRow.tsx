import {
  Eraser,
  GripVertical,
  Maximize2,
  Mic,
  MicOff,
  Minimize2,
  Power,
  Settings,
  Volume2,
  VolumeX,
} from "lucide-react";
import icon from "../src-tauri/icons/128x128.png";
import { drag, type Speaker } from "./api";
import { IconButton } from "./ui";

const streams = {
  me: { name: "Microphone", on: Mic, off: MicOff },
  others: { name: "PC audio", on: Volume2, off: VolumeX },
};

type Props = {
  open: boolean;
  on: Record<Speaker, boolean>;
  /** Whether something went wrong that can only be read in the panel. */
  problem: boolean;
  settingsOpen: boolean;
  canClear: boolean;
  disabled: boolean;
  onStream: (speaker: Speaker) => void;
  onClear: () => void;
  onSettings: () => void;
  onQuit: () => void;
  onToggle: () => void;
};

/** The controls for Laika itself. While the panel is closed, this row is all there is. */
export function AppRow(props: Props) {
  const { open, on, problem } = props;
  const startDrag = (e: React.MouseEvent) => {
    if (e.button === 0) drag();
  };

  return (
    <div className="flex h-[46px] shrink-0 items-center gap-0.5 px-1.5">
      <span className="cursor-grab py-2 text-dim" title="Drag to move" onMouseDown={startDrag}>
        <GripVertical size={19} aria-hidden />
      </span>
      {(["me", "others"] as const).map((speaker) => {
        const { name, on: OnIcon, off: OffIcon } = streams[speaker];
        return (
          <IconButton
            key={speaker}
            icon={on[speaker] ? OnIcon : OffIcon}
            label={name}
            aria-pressed={on[speaker]}
            title={
              on[speaker]
                ? `${name}: Laika is transcribing. Click to mute.`
                : `${name}: muted. Click to transcribe.`
            }
            disabled={props.disabled}
            className={on[speaker] ? "bg-live/15 text-live" : "text-dim"}
            onClick={() => props.onStream(speaker)}
          />
        );
      })}
      {/* Also a place to drag from. The bar has no room for the name, so it pops in with the panel. */}
      <span
        className="flex min-w-0 flex-1 items-center justify-center self-stretch overflow-hidden"
        onMouseDown={startDrag}
      >
        <span
          aria-hidden
          className={`flex shrink-0 items-center gap-2 font-semibold transition-[opacity,scale] ease-out ${open ? "scale-100 opacity-100 delay-75 duration-200" : "scale-50 opacity-0 duration-100"}`}
        >
          <img src={icon} alt="" draggable={false} className="size-7" />
          Laika
        </span>
      </span>
      {/* Only for the panel. It takes no room in the bar. */}
      <div
        className={`flex gap-0.5 overflow-hidden transition-opacity duration-200 ${open ? "" : "invisible w-0 opacity-0"}`}
      >
        <IconButton
          icon={Power}
          label="Quit Laika"
          className="enabled:hover:text-danger"
          onClick={props.onQuit}
        />
        <IconButton
          icon={Eraser}
          label="Clear the transcript and chat"
          disabled={!props.canClear}
          className="enabled:hover:text-danger"
          onClick={props.onClear}
        />
        <IconButton
          icon={Settings}
          label="Settings"
          aria-pressed={props.settingsOpen}
          disabled={props.disabled}
          className={props.settingsOpen ? "bg-white/10" : ""}
          onClick={props.onSettings}
        />
      </div>
      <IconButton
        icon={open ? Minimize2 : Maximize2}
        label={open ? "Close the panel" : problem ? "Something went wrong. Open to see." : "Open the panel"}
        aria-expanded={open}
        className={problem && !open ? "text-danger" : ""}
        onClick={props.onToggle}
      />
    </div>
  );
}
