import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";

type AppInfo = { version: string; os: string; speakers: ("me" | "others")[] };

export function App() {
  const [info, setInfo] = useState<AppInfo>();
  const [error, setError] = useState<string>();

  useEffect(() => {
    invoke<AppInfo>("app_info").then(setInfo, (e) => setError(String(e)));
  }, []);

  return (
    <main>
      <h1>Laika</h1>
      {error && <p role="alert">Can't reach the Rust core: {error}</p>}
      {info && (
        <p>
          Version {info.version} on {info.os}. Streams: {info.speakers.join(", ")}.
        </p>
      )}
    </main>
  );
}
