import terms from "../LICENSE?raw";
import { useState } from "react";
import { invoke } from "@tauri-apps/api/core";
export type Status = {
  platform: string;
  version: string;
  updates: boolean;
};
type Update = { version: string; file: string; sha256: string };
export function About({
  info,
  task,
}: {
  info: Status;
  task: (fn: () => Promise<void>) => Promise<void>;
}) {
  const [update, show] = useState<Update | null>(null);
  const [notices, setNotices] = useState("");
  const diagnostic = JSON.stringify(
    {
      product: "Arithfold",
      version: info.version,
      platform: info.platform,
      updatesConfigured: info.updates,
    },
    null,
    2,
  );
  return (
    <div className="prose">
      <p>
        Arithfold by Zerolab · Free software under GNU AGPL-3.0-only. No
        warranty.
      </p>
      <details>
        <summary>GNU Affero General Public License v3</summary>
        <pre
          tabIndex={0}
          style={{
            whiteSpace: "pre-wrap",
            maxHeight: "45vh",
            overflow: "auto",
          }}
        >
          {terms}
        </pre>
      </details>
      <h2>
        Manual updates · {info.version} · {info.platform}
      </h2>
      <p>
        Back up each project in Settings. Select the signed manifest, then the
        installer. Verification does not run the file. Keep your previous
        installer and backup until the upgrade is checked.
      </p>
      {info.updates ? (
        <button
          onClick={() =>
            task(async () => {
              show(null);
              show(
                await invoke<Update | null>("execute", {
                  request: { op: "verify_update" },
                }),
              );
            })
          }
        >
          Verify local update…
        </button>
      ) : (
        <p>Release verification key not supplied for this build.</p>
      )}
      {update && (
        <pre>
          Verified {update.file} · v{update.version} · SHA-256 {update.sha256}
        </pre>
      )}
      <details>
        <summary>Third-party notices</summary>
        <p>Development inventory only. Redistribution review is pending.</p>
        <button
          onClick={() =>
            task(async () => {
              const file = await fetch("/THIRD-PARTY.txt");
              if (!file.ok)
                throw Error("Build the offline package to view notices");
              const text = await file.text();
              if (!text.startsWith("Arithfold by Zerolab"))
                throw Error("Inventory unavailable");
              setNotices(text);
            })
          }
        >
          Read offline notices
        </button>
        {notices && (
          <pre
            tabIndex={0}
            style={{
              whiteSpace: "pre-wrap",
              maxHeight: "45vh",
              overflow: "auto",
            }}
          >
            {notices}
          </pre>
        )}
      </details>
      <h2>Diagnostics preview</h2>
      <p>Contains no financial rows or paths. Nothing is sent automatically.</p>
      <pre>{diagnostic}</pre>
      <a
        href={
          "data:application/json;charset=utf-8," +
          encodeURIComponent(diagnostic)
        }
        download="Arithfold-diagnostics.json"
      >
        Save diagnostics
      </a>
    </div>
  );
}
