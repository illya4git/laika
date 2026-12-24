import { Channel, invoke } from "@tauri-apps/api/core";

export type Speaker = "me" | "others";
export type Language = "auto" | "uk" | "ru" | "en";
export type Mode = "wordByWord" | "phraseByPhrase";

export type Settings = {
  baseUrl: string;
  model: string;
  apiKey: string;
  language: Language;
  /** Set by the user when the model ignores `language`. */
  detectsLanguage: boolean;
  mode: Mode;
  refreshMs: number;
  chat: ChatSettings;
};

export type Tools = "none" | "readFiles" | "all";

export type ChatSettings = {
  command: string;
  model: string;
  prompt: string;
  tools: Tools;
  context: string[];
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

/** Resolves after `stop`, once the last words have arrived. */
export function start(settings: Settings, onEvent: (event: PhraseEvent | ErrorEvent) => void) {
  const events = new Channel<PhraseEvent | ErrorEvent>();
  events.onmessage = onEvent;
  return invoke<void>("start", { settings, events });
}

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

export const stopChat = () => invoke<void>("stop_chat");

export const stop = () => invoke<void>("stop");
