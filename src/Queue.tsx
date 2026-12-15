import { role } from "./Roles";
import { invoke } from "@tauri-apps/api/core";
import { useEffect, useState } from "react";
type Item = {
  id: number;
  side: string;
  currency: string;
  ref: string;
  status: string;
  reason: string | null;
  latest: string | null;
  category: string;
  evidence: string;
  residual: string;
};
type Page = {
  count: number;
  more: boolean;
  items: Item[];
  totals: { side: string; currency: string; gross: string }[];
};
type Source = {
  name: string;
  line: number;
  headers: string[];
  values: string[];
};
type Props = {
  id: string;
  run: number;
  locked: boolean;
  refresh: () => Promise<void>;
  money: (n: string, c: string) => string;
  task: (work: () => Promise<void>) => Promise<void>;
  evidence?: () => void;
};
export function Queue({
  id,
  run,
  locked,
  refresh,
  money,
  task,
  evidence,
}: Props) {
  const [page, show] = useState<Page>(),
    [offset, move] = useState(0),
    [category, filter] = useState(""),
    [status, choose] = useState("pending"),
    [selected, inspect] = useState<{ item: Item; source: Source }>();
  const load = async (start: number) => {
    const result = await invoke<Page>("execute", {
      request: { op: "queue", id, run, category, status, offset: start },
    });
    show(result);
    move(start);
    inspect(undefined);
  };
  useEffect(() => {
    void task(() => load(0));
  }, []);
  return (
    <>
      <div className="panel">
        <div className="panel-head">
          <div>
            <h2>Filter the queue</h2>
            <p>
              Run {run}. These records still have money outstanding. A decision
              records your evidence; it does not allocate or move money. Fully
              allocated rows are in Evidence.
            </p>
          </div>
        </div>
        <p className="hint">
          <b>Start with the list.</b> Pick one record, open its original source,
          then choose a decision. Use a category to see one kind of problem at a
          time.
        </p>
        <form
          onSubmit={(e) => {
            e.preventDefault();
            void task(() => load(0));
          }}
        >
          <label>
            Category
            <select
              value={category}
              onChange={(e) => {
                filter(e.target.value);
                show(undefined);
                inspect(undefined);
              }}
            >
              <option value="">All categories</option>
              {[
                "amount",
                "conflict",
                "currency",
                "date",
                "direction",
                "duplicate",
                "fee",
                "input",
                "limit",
                "missing",
                "partial",
                "proposal",
                "reversed",
              ].map((c) => (
                <option key={c}>{c}</option>
              ))}
            </select>
          </label>
          <label>
            Review status
            <select
              value={status}
              onChange={(e) => {
                choose(e.target.value);
                show(undefined);
                inspect(undefined);
              }}
            >
              <option value="">All</option>
              <option value="pending">Pending or reopened</option>
              <option value="resolve">Resolved</option>
              <option value="reject">Rejected</option>
            </select>
          </label>
          <button className="primary">Show queue</button>
        </form>
      </div>
      {page && (
        <>
          <div className="row section-row">
            <div>
              <h2>{page.count} outstanding records</h2>
              <p className="row-sub">
                Gross outstanding by side and currency, counted once per record.
                Do not add across sides.
              </p>
            </div>
          </div>
          <div className="metrics">
            {page.totals.map((t) => (
              <div className="metric" key={t.side + t.currency}>
                <span>{role(t.side)} gross</span>
                <b>
                  {t.currency} {money(t.gross, t.currency)}
                </b>
              </div>
            ))}
          </div>
          <div className={selected ? "queue-split" : ""}>
            <div>
              <div className="grid">
                <table>
                  <thead>
                    <tr>
                      {[
                        "Source",
                        "Category",
                        "Reference",
                        "Decision",
                        "Latest evidence",
                        "Outstanding",
                      ].map((h) => (
                        <th key={h}>{h}</th>
                      ))}
                    </tr>
                  </thead>
                  <tbody>
                    {page.items.map((item) => (
                      <tr key={item.id}>
                        <td>
                          <button
                            onClick={() =>
                              task(async () =>
                                inspect({
                                  item,
                                  source: await invoke<Source>("execute", {
                                    request: { op: "record", id, record: item.id },
                                  }),
                                }),
                              )
                            }
                          >
                            Inspect record {item.id}
                          </button>{" "}
                          {item.side}
                        </td>
                        <td>{item.category}</td>
                        <td>{item.ref}</td>
                        <td>{item.status}</td>
                        <td>{item.latest ?? "—"}</td>
                        <td>
                          {item.currency} {money(item.residual, item.currency)}
                        </td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
              <div className="row pager">
                <button
                  disabled={!offset}
                  onClick={() => task(() => load(offset - 100))}
                >
                  Previous
                </button>
                <button
                  disabled={!page.more}
                  onClick={() => task(() => load(offset + 100))}
                >
                  Next
                </button>
              </div>
            </div>
            {selected && (
              <article className="inspector queue-inspector">
                <h2>
                  Original source · {selected.source.name} · row{" "}
                  {selected.source.line}
                </h2>
                <p>
                  Record {selected.item.id} · {selected.item.evidence} ·{" "}
                  {selected.item.status} {selected.item.reason}
                </p>
                <dl>
                  {selected.source.values.map((x, i) => (
                    <div key={i}>
                      <dt>{selected.source.headers[i] ?? `Column ${i + 1}`}</dt>
                      <dd>{x}</dd>
                    </div>
                  ))}
                </dl>
                {!locked && (
                  <form
                    key={selected.item.id}
                    onSubmit={(e) => {
                      e.preventDefault();
                      const fields = Object.fromEntries(
                        new FormData(e.currentTarget),
                      );
                      void task(async () => {
                        await invoke("execute", {
                          request: {
                            op: "review",
                            id,
                            run,
                            record: selected.item.id,
                            ...fields,
                          },
                        });
                        await load(
                          page?.items.length === 1
                            ? Math.max(0, offset - 100)
                            : offset,
                        );
                        await refresh();
                      });
                    }}
                  >
                    <label>
                      Decision
                      <select name="action">
                        <option value="note">Add note</option>
                        <option value="resolve">Resolve</option>
                        <option value="reject">Reject</option>
                        <option value="reopen">Reopen</option>
                      </select>
                    </label>
                    <label>
                      Evidence
                      <input name="reason" required maxLength={512} />
                    </label>
                    <button>Save decision</button>
                  </form>
                )}
                <div className="row">
                  {evidence && (
                    <button onClick={evidence}>Open evidence</button>
                  )}
                  <button onClick={() => inspect(undefined)}>
                    Close inspection
                  </button>
                </div>
              </article>
            )}
          </div>
        </>
      )}
    </>
  );
}
