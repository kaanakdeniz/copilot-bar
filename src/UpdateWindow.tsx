import { getCurrentWindow } from "@tauri-apps/api/window";
import { useEffect, useState } from "react";
import { api, inTauri } from "./backend";
import { CopilotIcon } from "./components";
import type { UpdateState } from "./types";

/** Where an update stands, for the update window: one line, and how far along it is. */
export function updateProgress(u: UpdateState): { title: string; detail: string; step: number | null; failed: boolean } {
  switch (u.state) {
    case "downloading":
      return { title: `Updating to CopilotBar ${u.version}`, detail: "Downloading and checking the signature…", step: 1, failed: false };
    case "installing":
      return { title: `Updating to CopilotBar ${u.version}`, detail: "Installing…", step: 2, failed: false };
    case "restarting":
      return { title: `CopilotBar ${u.version} is installed`, detail: "Restarting… CopilotBar will be back in the menu bar in a moment.", step: 3, failed: false };
    case "error":
      return { title: "The update didn't finish", detail: u.message, step: null, failed: true };
    default:
      return { title: "Updating CopilotBar", detail: "Preparing…", step: 0, failed: false };
  }
}

const STEPS = 3;

function closeWindow() {
  if (inTauri) void getCurrentWindow().close();
}

export default function UpdateWindow() {
  const [update, setUpdate] = useState<UpdateState>({ state: "idle" });
  useEffect(() => {
    api.updateState().then(setUpdate).catch(() => {});
    return api.onUpdate(setUpdate);
  }, []);
  const p = updateProgress(update);
  return (
    <main className="update-pane" role="status" aria-live="polite">
      <div className="update-head">
        <CopilotIcon size={28} />
        <div className="update-text">
          <b>{p.title}</b>
          <span className="update-detail" style={p.failed ? { color: "var(--orange-text)" } : undefined}>{p.detail}</span>
        </div>
      </div>
      {p.failed ? (
        <div className="update-actions">
          {update.state === "error" && update.url && <button className="btn" onClick={() => api.openUpdate()}>Open the release page</button>}
          <button className="btn primary" onClick={closeWindow}>Close</button>
        </div>
      ) : (
        <div className="update-bar" role="progressbar" aria-valuemin={0} aria-valuemax={STEPS} aria-valuenow={p.step ?? 0}>
          <div className="update-bar-fill" style={{ width: `${(((p.step ?? 0) + 0.5) / (STEPS + 0.5)) * 100}%` }} />
        </div>
      )}
    </main>
  );
}
