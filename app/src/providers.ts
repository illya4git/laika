import type { Provider } from "./api";
import type { Options } from "./ui";

const efforts = {
  low: ["low", "Low"],
  medium: ["medium", "Medium"],
  high: ["high", "High"],
  xhigh: ["xhigh", "Extra high"],
  max: ["max", "Max"],
} as const;

type Effort = keyof typeof efforts;

type Info = {
  /** Who answers. */
  name: string;
  /** The program that the user installs. */
  program: string;
  /** From light to heavy, with what each is for. */
  models: Options;
  efforts: readonly Effort[];
  /** For models that offer fewer. Others are refused. */
  effortsOf?: Record<string, readonly Effort[]>;
};

export const providers: Record<Provider, Info> = {
  claude: {
    name: "Claude Code",
    program: "Claude Code",
    models: [
      ["haiku", "Haiku", "For simple tasks"],
      ["sonnet", "Sonnet", "For everyday tasks"],
      ["opus", "Opus", "For complex tasks"],
    ],
    efforts: ["low", "medium", "high", "xhigh", "max"],
  },
  antigravity: {
    name: "Antigravity",
    program: "Antigravity CLI",
    models: [
      ["gemini-helium", "Helium", "For quick tasks"],
      ["gemini-4-hydrogen", "Hydrogen", "For everyday tasks"],
      ["gemini-4-neon", "Neon", "For complex tasks"],
      ["gemini-4-carbon", "Carbon", "For the hardest tasks"],
    ],
    efforts: ["low", "medium", "high", "xhigh"],
    effortsOf: { "gemini-4-carbon": ["low", "medium", "high"] },
  },
};

export const providerOptions = Object.entries(providers).map(([id, p]) => [id, p.name] as const);

export function effortOptions(provider: Provider, model: string): Options {
  const { effortsOf, efforts: all } = providers[provider];
  return [["", "Default effort"], ...(effortsOf?.[model] ?? all).map((id) => efforts[id])];
}
