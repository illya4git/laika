import type { Speaker } from "./api";

const streams = {
  me: {
    name: "Microphone",
    icon: (
      <>
        <rect x="9" y="3" width="6" height="11" rx="3" />
        <path d="M5 11a7 7 0 0 0 14 0M12 18v3" />
      </>
    ),
  },
  others: {
    name: "PC audio",
    icon: (
      <>
        <path d="M4 9.5v5h3.5L12 18.5v-13L7.5 9.5z" />
        <path d="M15.5 9a4 4 0 0 1 0 6M18 6.5a8 8 0 0 1 0 11" />
      </>
    ),
  },
};

type Props = { speaker: Speaker; muted: boolean; onToggle: () => void };

/** Turns one side of the conversation on or off. */
export function StreamButton({ speaker, muted, onToggle }: Props) {
  const { name, icon } = streams[speaker];
  return (
    <button
      className="icon"
      aria-label={name}
      aria-pressed={!muted}
      title={muted ? `${name} is muted. Click to unmute.` : `${name} is on. Click to mute.`}
      onClick={onToggle}
    >
      <svg viewBox="0 0 24 24" aria-hidden="true">
        {icon}
        {muted && <path className="slash" d="M4 4l16 16" />}
      </svg>
    </button>
  );
}
