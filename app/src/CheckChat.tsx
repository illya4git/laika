import { useState } from "react";
import { checkChat, type Account, type ChatSettings } from "./api";
import { providers } from "./providers";
import { button } from "./ui";

type State = "idle" | "running" | { account: Account } | { error: string };

function describe(program: string, { email, plan, expiresAt }: Account) {
  const parts = [`${program} works.`];
  if (email) parts.push(`Signed in as ${email}${plan ? ` (${plan} plan)` : ""}.`);
  if (expiresAt) {
    const date = new Date(expiresAt).toLocaleDateString("en-GB", { dateStyle: "long" });
    parts.push(`Your login expires by ${date}.`);
  }
  return parts.join(" ");
}

export function CheckChat({ settings }: { settings: ChatSettings }) {
  const [state, setState] = useState<State>("idle");
  const { program, models } = providers[settings.provider];
  const { model } = settings[settings.provider];
  const modelName = models.find(([id]) => id === model)?.[1] ?? model;

  async function check() {
    setState("running");
    try {
      setState({ account: await checkChat(settings) });
    } catch (e) {
      setState({ error: String(e) });
    }
  }

  return (
    <div className="mb-3.5 grid justify-items-start gap-2">
      <button type="button" className={button} disabled={state === "running"} onClick={check}>
        {state === "running" ? "Testing…" : `Test ${program}`}
      </button>
      <div role="status" className="wrap-anywhere">
        {typeof state === "object" &&
          ("account" in state ? (
            <p>{describe(program, state.account)}</p>
          ) : (
            <p className="text-danger first-letter:uppercase">{state.error}</p>
          ))}
      </div>
      <small>Checks the command and your login, then asks {modelName} one tiny question.</small>
    </div>
  );
}
