import { role, Roles } from "./Roles";
import { useState } from "react";
import { Statements, type Statement } from "./Statements";
import { invoke } from "@tauri-apps/api/core";
export type Snapshot = {
  id: number;
  run: number;
  end: string;
  open: number;
  count: number;
};
type Report = {
  meta: {
    balances?: Statement[];
    run: number;
    rule: number;
    count: number;
    selected?: number;
    limited: number;
    issues: number;
    open: number;
    scope: { start: string; end: string };
    reason: string;
  };
  rows: {
    id: number;
    ref: string;
    side: string;
    currency: string;
    original: string;
    historical: string | null;
    asOf: string | null;
    allocated: string;
    residual: string;
    review: string | null;
  }[];
};
type Props = {
  ar: boolean | null;
  payout: boolean;
  id: string;
  run: number | null;
  closed: boolean;
  archived: boolean;
  snapshots: Snapshot[];
  task: (fn: () => Promise<void>) => Promise<void>;
  change: (action: string, reason: string) => void;
  download: (options: Record<string, unknown>) => void;
  money: (n: string, c: string) => string;
};
export function Reports({
  ar,
  payout,
  id,
  run,
  closed,
  archived,
  snapshots,
  task,
  change,
  download,
  money,
}: Props) {
  const [filters, filter] = useState({ currency: "", side: "", open: false });
  const [format, choose] = useState("csv");
  const [preview, set] = useState<{
    snapshot: number;
    offset: number;
    report: Report;
  }>();
  const load = (snapshot: number, offset = 0) =>
    task(async () => {
      const report = await invoke<Report>("execute", {
        request: { op: "snapshot", id, snapshot, offset, ...filters },
      });
      set({ snapshot, offset, report });
    });
  return (
    <>
      <div className="panel">
        <div className="panel-head">
          <div>
            <h2>Period close</h2>
            <p>
              Finalizing preserves the run through the period end, including
              prior outstanding items. It does not resolve exceptions. Reopening
              retains every saved snapshot.
            </p>
          </div>
        </div>
        {run && !archived ? (
          <form
            key={`${run}-${closed}`}
            onSubmit={(e) => {
              e.preventDefault();
              change(
                closed ? "reopen" : "finalize",
                String(new FormData(e.currentTarget).get("closeReason")),
              );
            }}
          >
            <label>
              Run {run} · {closed ? "Finalized" : "In review"}
              <input
                name="closeReason"
                placeholder="Reason or closing note"
                required
                maxLength={512}
              />
            </label>
            <button
              className="primary"
              data-action={closed ? "reopen" : "finalize"}
            >
              {closed ? "Reopen run" : "Finalize snapshot"}
            </button>
          </form>
        ) : (
          <p>
            {archived
              ? "Archived project"
              : "Complete a reconciliation run to finalize."}
          </p>
        )}
      </div>
      <h2>Saved snapshots</h2>
      <div className="panel">
        <div className="filter-row">
          <label>
            Currency
            <input
              value={filters.currency}
              placeholder="All"
              maxLength={3}
              onChange={(e) => {
                set(undefined);
                filter({
                  ...filters,
                  currency: e.target.value.trim().toUpperCase(),
                });
              }}
            />
          </label>
          <label>
            Source
            <select
              value={filters.side}
              onChange={(e) => {
                set(undefined);
                filter({ ...filters, side: e.target.value });
              }}
            >
              <option value="">All</option>
              <Roles ar={ar} payout={payout} />
            </select>
          </label>
          <label>
            <input
              type="checkbox"
              checked={filters.open}
              onChange={(e) => {
                set(undefined);
                filter({ ...filters, open: e.target.checked });
              }}
            />{" "}
            Outstanding only
          </label>
        </div>
      </div>
      {!snapshots.length && <p>No finalized snapshots yet.</p>}
      {snapshots.map((s) => (
        <div key={s.id} className="row snapshot-row">
          <strong>Snapshot {s.id}</strong>
          <span>
            Run {s.run} · through {s.end} · {s.open} of {s.count} outstanding
          </span>
          <button onClick={() => load(s.id)}>Inspect snapshot</button>
        </div>
      ))}
      {preview && (
        <>
          <h2>Frozen records · snapshot {preview.snapshot}</h2>
          <div className="row">
            <strong>
              {preview.report.meta.selected ?? preview.report.meta.count}{" "}
              selected records
            </strong>
            <label>
              Export format
              <select value={format} onChange={(e) => choose(e.target.value)}>
                <option value="csv">CSV</option>
                <option value="xlsx">XLSX</option>
                <option value="pdf">PDF</option>
              </select>
            </label>
            <button
              disabled={preview.report.rows.length === 0}
              onClick={() =>
                download({ ...filters, format, snapshot: preview.snapshot })
              }
            >
              Export snapshot
            </button>
          </div>
          <small>
            Exported amounts are exact signed minor units. Snapshot counts below
            include all rows before filtering.
          </small>
          <p>
            Rule v{preview.report.meta.rule} · {preview.report.meta.reason}
          </p>
          <p>
            {preview.report.meta.open} outstanding records ·{" "}
            {preview.report.meta.issues} quarantined rows ·{" "}
            {preview.report.meta.limited} limited components
          </p>
          {!ar && !payout && preview.report.meta.balances && (
            <Statements items={preview.report.meta.balances} money={money} />
          )}
          <h2>Selected records</h2>
          <div className="grid">
            <table>
              <thead>
                <tr>
                  {[
                    "ID",
                    "Source",
                    "Reference",
                    "Review",
                    "Imported",
                    "Allocated",
                    "Outstanding",
                  ].map((k) => (
                    <th key={k}>{k}</th>
                  ))}
                </tr>
              </thead>
              <tbody>
                {preview.report.rows.map((r) => (
                  <tr key={r.id}>
                    <td>{r.id}</td>
                    <td>
                      {role(r.side)} · {r.currency}
                    </td>
                    <td>
                      {r.ref}
                      {r.asOf && (
                        <small>
                          {" "}
                          · Opening {r.asOf} · historical original{" "}
                          {r.historical
                            ? money(r.historical, r.currency)
                            : "unknown"}
                        </small>
                      )}
                    </td>
                    <td>{r.review ?? "—"}</td>
                    {[r.original, r.allocated, r.residual].map((n, i) => (
                      <td key={i}>{money(n, r.currency)}</td>
                    ))}
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
          <div className="row">
            <button
              disabled={!preview.offset}
              onClick={() => load(preview.snapshot, preview.offset - 100)}
            >
              Previous
            </button>
            <button
              disabled={
                preview.offset + 100 >=
                (preview.report.meta.selected ?? preview.report.meta.count)
              }
              onClick={() => load(preview.snapshot, preview.offset + 100)}
            >
              Next
            </button>
          </div>
        </>
      )}
    </>
  );
}
