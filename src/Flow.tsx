import { role } from "./Roles";
import { useState } from "react";
type Edge = {
  bank: number;
  role?: string;
  ledger: number;
  state: string;
  reason: string;
  amount: string | null;
  decision?: number;
  undo?: number;
};
export type Trace = {
  run: number;
  focus: {
    id: number;
    side: string;
    currency: string;
    input: string;
    allocated: string;
    residual: string;
  };
  state: string;
  reason: string;
  offset: number;
  count: number;
  filter: string;
  edges: Edge[];
};
type Props = {
  trace: Trace;
  money: (value: string, code: string) => string;
  inspect: (id: number) => void;
  load: (id: number, state: string, offset: number) => void;
  close: () => void;
};
export function Flow({ trace: t, money, inspect, load, close }: Props) {
  const [zoom, scale] = useState(100);
  const r = t.focus;
  const ar = ["I", "P", "C"].includes(r.side);
  const payout = ["S", "F", "R", "D"].includes(r.side);
  const amount = (n: string) => `${r.currency} ${money(n, r.currency)}`;
  const status = (e: Edge) =>
    e.state +
    (e.decision ? ` · #${e.decision}` : "") +
    (e.undo ? ` by #${e.undo}` : "");
  const value = (e: Edge) =>
    e.amount == null ? "Not comparable" : amount(e.amount);
  const source = (id: number, label: string) => (
    <button onClick={() => inspect(id)}>
      {label} {id}
    </button>
  );
  return (
    <article id="flow" tabIndex={-1} className="inspector">
      <div className="row">
        <h2>
          Run {t.run} · {role(r.side)} {r.id} · {t.reason}
        </h2>
        <button onClick={close}>Close trace</button>
      </div>
      <p>
        Input {amount(r.input)} · Net allocated {amount(r.allocated)} ·
        Remaining {amount(r.residual)}
      </p>
      <div className="row">
        <label>
          Link type
          <select
            value={t.filter}
            onChange={(e) => load(r.id, e.target.value, 0)}
          >
            <option value="">All links</option>
            {["Confirmed", "Reversed", "Proposed", "Ambiguous", "Conflict"].map(
              (s) => (
                <option key={s}>{s}</option>
              ),
            )}
          </select>
        </label>
        <div className="segmented">
          <button disabled={zoom <= 75} onClick={() => scale(zoom - 25)}>
            Zoom out
          </button>
          <span>{zoom}%</span>
          <button disabled={zoom >= 200} onClick={() => scale(zoom + 25)}>
            Zoom in
          </button>
        </div>
      </div>
      <small>
        {payout
          ? "Sale → fee, refund or deposit"
          : ar
            ? "Invoice → settlement"
            : "Bank → ledger"}{" "}
        is the matching direction, not a payment. Dashed links are not active
        allocations. Proposals reflect the original run.
      </small>
      {!t.edges.length ? (
        <p>
          {t.filter
            ? "No links match this filter."
            : t.state === "Limited"
              ? "Search limited. No complete link set."
              : "No linked counterpart."}{" "}
          {source(r.id, "Source")}
        </p>
      ) : (
        <>
          <div
            className="flow-canvas"
            tabIndex={0}
            aria-label="Record relationships, equivalent table below"
          >
            <div
              style={{
                width: `${zoom}%`,
                minWidth: `${zoom * 6}px`,
                fontSize: `${zoom}%`,
              }}
            >
              {t.edges.map((e, i) => (
                <div className="flow-edge" key={i}>
                  {source(e.bank, payout ? "Sale" : ar ? "Invoice" : "Bank")}
                  <div className={e.state === "Confirmed" ? "posted" : ""}>
                    <strong>{status(e)}</strong>
                    <span>{value(e)}</span>
                  </div>
                  {source(
                    e.ledger,
                    payout ? role(e.role ?? "D") : ar ? "Settlement" : "Ledger",
                  )}
                </div>
              ))}
            </div>
          </div>
          <div className="grid">
            <table>
              <caption>
                Link details · {t.offset + 1}–{t.offset + t.edges.length} of{" "}
                {t.count}
              </caption>
              <thead>
                <tr>
                  <th>{payout ? "Sale" : ar ? "Invoice" : "From bank"}</th>
                  <th>
                    {payout
                      ? "Settlement line"
                      : ar
                        ? "Payment / credit"
                        : "To ledger"}
                  </th>
                  <th>Status</th>
                  <th>Evidence</th>
                  <th>Signed amount</th>
                </tr>
              </thead>
              <tbody>
                {t.edges.map((e, i) => (
                  <tr key={i}>
                    <td>
                      {source(
                        e.bank,
                        payout ? "Sale" : ar ? "Invoice" : "Bank",
                      )}
                    </td>
                    <td>
                      {source(
                        e.ledger,
                        payout
                          ? role(e.role ?? "D")
                          : ar
                            ? "Settlement"
                            : "Ledger",
                      )}
                    </td>
                    <td>{status(e)}</td>
                    <td>{e.reason}</td>
                    <td>{value(e)}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
          {t.count > 12 && (
            <div className="row">
              <button
                disabled={!t.offset}
                onClick={() => load(r.id, t.filter, t.offset - 12)}
              >
                Previous links
              </button>
              <button
                disabled={t.offset + 12 >= t.count}
                onClick={() => load(r.id, t.filter, t.offset + 12)}
              >
                Next links
              </button>
            </div>
          )}
        </>
      )}
    </article>
  );
}
