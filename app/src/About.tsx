import { getVersion } from "@tauri-apps/api/app";
import { openUrl } from "@tauri-apps/plugin-opener";
import { useEffect, useState } from "react";
import icon from "../src-tauri/icons/128x128.png";
import { button } from "./ui";

const ICON_URL = "https://www.flaticon.com/free-icons/siberian";

/** Written by `scripts/licenses.mjs`. `texts` in a package point into the shared list. */
type Licenses = {
  packages: {
    name: string;
    version: string;
    license: string;
    url: string;
    authors: string[];
    texts: number[];
  }[];
  texts: string[];
};

export function About() {
  const [version, setVersion] = useState("");
  const [licenses, setLicenses] = useState<Licenses>();
  const [error, setError] = useState<string>();

  useEffect(() => {
    getVersion().then(setVersion, () => {});
  }, []);

  async function load() {
    try {
      setLicenses(await (await fetch("/licenses.json")).json());
    } catch (e) {
      setError(`Can't load the licences: ${e}`);
    }
  }

  return (
    <div className="grid gap-4 select-text">
      <div className="flex items-center gap-3">
        <img src={icon} alt="" className="size-16" />
        <div>
          <h1 className="text-lg font-semibold">Laika {version}</h1>
          <p className="text-dim">AI meeting assistant with live transcription</p>
        </div>
      </div>
      <hr />
      <section>
        <h2 className="mb-1 font-semibold">App icon</h2>
        <a
          href={ICON_URL}
          title="siberian icons"
          className="text-accent underline"
          onClick={(e) => {
            // A normal link would replace Laika's own page.
            e.preventDefault();
            openUrl(ICON_URL).catch((e) => setError(String(e)));
          }}
        >
          Siberian icons created by Maxim Kulikov - Flaticon
        </a>
      </section>
      <hr />
      <section>
        <h2 className="mb-1 font-semibold">Open-source software</h2>
        <p>
          Laika is built with Tauri, React, Tailwind CSS, Lucide icons, the earshot speech detector
          and many smaller libraries.
        </p>
        {!licenses && (
          <button type="button" className={`${button} mt-2`} onClick={load}>
            Show all licences
          </button>
        )}
        {licenses && (
          <ul className="mt-2">
            {licenses.packages.map((p) => (
              <li key={`${p.name} ${p.version}`} className="border-t border-line">
                <details>
                  <summary className="flex cursor-pointer gap-2 py-1 hover:bg-white/5">
                    <span className="flex-1 wrap-anywhere">
                      {p.name} <span className="text-dim">{p.version}</span>
                    </span>
                    <span className="max-w-[45%] text-right text-dim">{p.license}</span>
                  </summary>
                  <div className="pb-2 text-xs wrap-anywhere whitespace-pre-wrap text-dim">
                    {p.url}
                    {p.authors.length > 0 && `\n${p.authors.join(", ")}`}
                    {p.texts.map((text) => (
                      <p key={text} className="mt-2 border-t border-line pt-2">
                        {licenses.texts[text]}
                      </p>
                    ))}
                  </div>
                </details>
              </li>
            ))}
          </ul>
        )}
      </section>
      {error && (
        <p role="alert" className="text-danger">
          {error}
        </p>
      )}
    </div>
  );
}
