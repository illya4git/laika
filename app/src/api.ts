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
};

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

export const stop = () => invoke<void>("stop");
