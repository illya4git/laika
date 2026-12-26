import { Channel, invoke } from "@tauri-apps/api/core";
import { listen as onEvent } from "@tauri-apps/api/event";

export type Speaker = "me" | "others";
export type Language = "auto" | "uk" | "ru" | "en";
export type Mode = "wordByWord" | "phraseByPhrase";

export type Settings = {
  baseUrl: string;
  model: string;
  apiKey: string;
  language: Language;
  mode: Mode;
  refreshMs: number;
  /** How solid the window's background is, in percent. */
  opacity: number;
  /** Such as "Ctrl+Alt+Space". Empty for none. */
  hotkey: string;
  /** Also like that. Only used on Windows. */
  screenshotHotkey: string;
  hideFromCapture: boolean;
  quickPrompts: QuickPrompt[];
  chat: ChatSettings;
};

/** A button that sends `prompt`. An empty `hotkey` means none. */
export type QuickPrompt = { name: string; prompt: string; hotkey: string };

export type Provider = "claude" | "antigravity";

/** What each provider has its own of. */
export type ProgramSettings = {
  command: string;
  model: string;
  /** Empty for the model's default. */
  effort: string;
};

export type ChatSettings = Record<Provider, ProgramSettings> & {
  provider: Provider;
  prompt: string;
  /** Lets the AI run commands and change files. */
  allTools: boolean;
};

export type ChatEvent = { type: "text"; text: string } | { type: "tool"; name: string };

export type PhraseEvent = {
  type: "phrase";
  speaker: Speaker;
  phrase: number;
  startMs: number;
  endMs: number;
  stable: string;
  tentative: string;
  done: boolean;
};

export type ErrorEvent = { type: "error"; speaker: Speaker; message: string };

export const loadSettings = () => invoke<Settings>("load_settings");
export const saveSettings = (settings: Settings) => invoke<void>("save_settings", { settings });

/**
 * Transcribes one side of the call, replacing an earlier `listen` for it.
 * Resolves after that or `mute`, once its last words have arrived.
 */
export function listen(
  settings: Settings,
  speaker: Speaker,
  onEvent: (event: PhraseEvent | ErrorEvent) => void,
) {
  const events = new Channel<PhraseEvent | ErrorEvent>();
  events.onmessage = onEvent;
  return invoke<void>("listen", { settings, speaker, events });
}

export const mute = (speaker: Speaker) => invoke<void>("mute", { speaker });

/** Resolves when the answer is complete. After a failure, the next message must be fresh. */
export function ask(
  settings: ChatSettings,
  message: string,
  fresh: boolean,
  onEvent: (event: ChatEvent) => void,
) {
  const events = new Channel<ChatEvent>();
  events.onmessage = onEvent;
  return invoke<void>("ask", { settings, message, fresh, events });
}

/** A copy that the AI can read. `version` changes when the file is added again. */
export type ContextFile = { name: string; version: number };

export const listFiles = () => invoke<ContextFile[]>("list_files");
/** These two return all files that are there afterwards. */
export const addFile = (path: string) => invoke<ContextFile[]>("add_file", { path });
export const removeFile = (name: string) => invoke<ContextFile[]>("remove_file", { name });

/** Saves a file for one question. Returns its path inside the AI's folder. */
export const attach = (name: string, contents: ArrayBuffer) =>
  invoke<string>("attach", contents, { headers: { name: encodeURIComponent(name) } });
export const detach = (path: string) => invoke<void>("detach", { path });

/** A PNG of the screen that the mouse is on. Only works on Windows. */
export const screenshot = () => invoke<ArrayBuffer>("screenshot");

export type Account = { email: string | null; plan: string | null; expiresAt: string | null };

/** Tries the command, the login and the model. Uses a little of the user's plan. */
export const checkChat = (settings: ChatSettings) => invoke<Account>("check_chat", { settings });

export const stopChat = () => invoke<void>("stop_chat");

/** Where the collapsed bar is inside the window, in CSS pixels. */
export type Bar = { x: number; y: number; width: number; height: number };

/** `headroom` is the space above the panel, which it can grow into for notices. */
export type Place = { bar: Bar; headroom: number };

export const place = () => invoke<Place>("place");
/**
 * Makes room for the panel, with `extra` pixels above it for notices. The bar may end up elsewhere
 * inside the window.
 */
export const expand = (extra: number) => invoke<Place>("expand", { extra });
/** Changes `extra` while the panel is open. */
export const setExtra = (extra: number) => invoke<Place>("set_extra", { extra });
export const collapse = () => invoke<void>("collapse");
export const drag = () => invoke<void>("drag");
export const quit = () => invoke<void>("quit");
/** `action` is what `onHotkey` gets. A hotkey is off if `keys` is empty. */
export type Hotkey = { keys: string; action: "panel" | "screenshot" | `prompt ${number}` };
/** Replaces all hotkeys. */
export const setHotkeys = (hotkeys: Hotkey[]) => invoke<void>("set_hotkeys", { hotkeys });
export const setHiddenFromCapture = (hidden: boolean) =>
  invoke<void>("set_hidden_from_capture", { hidden });
export const onHotkey = (run: (action: Hotkey["action"]) => void) =>
  onEvent<Hotkey["action"]>("hotkey", (event) => run(event.payload));
/** Runs when the user starts Laika again while it's running. */
export const onStartedAgain = (action: () => void) => onEvent("open", action);
