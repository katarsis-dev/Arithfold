import { useRef, useState } from "react";
type Metrics = {
  automatic: number;
  review: number;
  ambiguous: number;
  ruleConflicts: number;
  limited: number;
  covered: number;
  openInputs: number;
  residuals: Record<string, string>;
};
type Leg = {
  state: string;
  reason: string;
  ids: number[];
  members: number;
  posted: string;
  residual: string;
};
type Comparison = {
  labels: null | {
    count: number;
    baselineErrors: number;
    candidateErrors: number;
    resolved: number;
    newErrors: number;
    hash: string;
    examples: {
      bank: number;
      expected: number | null;
      before: number | null;
      after: number | null;
    }[];
  };
  run: number;
  basis: number;
  version: number;
  baseline: Metrics;
  candidate: Metrics;
  inputHash: string;
  changedRecords: number;
  changedBaselineGroups: number;
  changedCandidateGroups: number;
  changedLegs: number;
  newAmbiguousRecords: number;
  changes: { id: number; currency: string; before: Leg; after: Leg }[];
};
type Props = {
  bank: boolean;
  runs: { id: number; rule: number }[];
  versions: {
    id: number;
    config: {
      auto: boolean;
      sequence?: number[];
      days: number;
      tolerance: string | number;
      text: boolean;
      weighted?: { currency: string; minimum: number };
      fee?: { currency: string; minor: string };
    };
  }[];
  compare: (
    run: number,
    version: number,
    offset: number,
    labels: string,
  ) => Promise<Comparison>;
  task: (fn: () => Promise<void>) => Promise<void>;
  money: (value: string, currency: string) => string;
};
export function Replay({ runs, versions, compare, task, money, bank }: Props) {
  const labels = useRef<HTMLTextAreaElement>(null);
  const [report, set] = useState<Comparison>();
  const [offset, page] = useState(0);
  if (!runs.length)
    return <p>Save a reconciliation run before comparing historical inputs.</p>;
  const load = (run: number, version: number, start: number) =>
    task(async () => {
      const result = await compare(
        run,
        version,
        start,
        labels.current?.value ?? "",
      );
      set(result);
      page(start);
    });
  const leg = (l: Leg, c: string) => (
    <td>
      {l.state} · {l.reason}
      <small>
        IDs {l.ids.join(", ")}
        {l.members > l.ids.length ? " …" : ""}
      </small>
      Allocated {money(l.posted, c)} · left {money(l.residual, c)}
    </td>
  );
  return (
    <>
      <div className="panel">
        <div className="panel-head">
          <div>
            <h2>Historical comparison</h2>
            <p>
              Use the original inputs and pre-run balances. Later corrections
              and manual decisions are excluded. This comparison never posts or
              publishes changes.
            </p>
          </div>
        </div>
        <form
          onChange={() => set(undefined)}
          onSubmit={(e) => {
            e.preventDefault();
            const q = new FormData(e.currentTarget);
            void load(Number(q.get("run")), Number(q.get("version")), 0);
          }}
        >
          <label>
            Baseline
            <select
              name="run"
              onChange={() => {
                if (labels.current) labels.current.value = "";
              }}
            >
              {runs.map((r) => (
                <option key={r.id} value={r.id}>
                  Run {r.id} · rule v{r.rule}
                </option>
              ))}
            </select>
          </label>
          <label>
            Candidate policy
            <select name="version">
              {versions.map(({ id, config: c }) =>
                c.sequence ? (
                  <option key={id} value={id}>
                    v{id} · sequence v{c.sequence.join(" → v")}
                  </option>
                ) : (
                  <option key={id} value={id}>
                    v{id} · {c.auto ? "strict" : "manual"} · {c.days} days ·{" "}
                    {c.tolerance} minor {c.text ? "· note" : ""}
                    {c.weighted &&
                      ` · weighted ${c.weighted.currency} ≥ ${c.weighted.minimum}`}
                    {c.fee && ` · fee ${c.fee.currency} ${c.fee.minor} minor`}
                  </option>
                ),
              )}
            </select>
          </label>
          {bank && (
            <details>
              <summary>Reviewed bank outcomes (optional)</summary>
              <label>
                Bank ID, expected automatic ledger ID
                <textarea
                  name="labels"
                  ref={labels}
                  rows={4}
                  spellCheck={false}
                  placeholder={"1,4\n2,-"}
                />
              </label>
              <p className="hint">
                One pair per line from this frozen run. Use a dash for no
                automatic link. Only listed bank records are evaluated. Labels
                are not saved.
              </p>
            </details>
          )}
          <button className="primary">Compare frozen run</button>
          {report && (
            <button
              type="button"
              onClick={() => {
                set(undefined);
                if (labels.current) labels.current.value = "";
              }}
            >
              Discard comparison
            </button>
          )}
        </form>
      </div>
      {report && (
        <>
          <h2>
            {report.changedRecords} changed records ·{" "}
            {report.changedBaselineGroups} baseline groups →{" "}
            {report.changedCandidateGroups} candidate groups ·{" "}
            {report.changedLegs} changed allocation legs ·{" "}
            {report.newAmbiguousRecords} newly ambiguous records
          </h2>
          <small>Frozen input SHA-256 · {report.inputHash}</small>
          <div className="grid">
            <table>
              <thead>
                <tr>
                  {[
                    "Policy",
                    "Auto groups",
                    "Review groups",
                    "Rule conflicts",
                    "Ambiguous",
                    "Limited",
                    "Auto-covered / open records",
                  ].map((x) => (
                    <th key={x}>{x}</th>
                  ))}
                </tr>
              </thead>
              <tbody>
                {[report.baseline, report.candidate].map((m, i) => (
                  <tr key={i}>
                    <td>
                      {i
                        ? "Candidate v" + report.version
                        : "Baseline v" + report.basis}
                    </td>
                    <td>{m.automatic}</td>
                    <td>{m.review}</td>
                    <td>{m.ruleConflicts}</td>
                    <td>{m.ambiguous}</td>
                    <td>{m.limited}</td>
                    <td>
                      {m.covered} / {m.openInputs}
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
          <p>
            Coverage is not precision.{" "}
            {report.labels
              ? "Errors compare automatic links with supplied labels only."
              : "No reviewed labels supplied."}
          </p>
          {report.labels && (
            <section className="panel">
              <h3>{report.labels.count} labeled bank records</h3>
              <p>
                Baseline errors {report.labels.baselineErrors} · Candidate
                errors {report.labels.candidateErrors} ·{" "}
                {report.labels.resolved} resolved · {report.labels.newErrors}{" "}
                new
              </p>
              <small>Label SHA-256 · {report.labels.hash}</small>
              {report.labels.examples.length > 0 && (
                <p>First 25 disagreements, in bank ID order</p>
              )}
              {report.labels.examples.map((e) => (
                <p key={e.bank}>
                  Bank {e.bank} · expected {e.expected ?? "none"} · baseline{" "}
                  {e.before ?? "none"} → candidate {e.after ?? "none"}
                </p>
              ))}
            </section>
          )}
          <div className="grid">
            <table>
              <thead>
                <tr>
                  <th>Signed residual</th>
                  <th>Baseline</th>
                  <th>Candidate</th>
                </tr>
              </thead>
              <tbody>
                {Object.entries(report.baseline.residuals).map(
                  ([key, value]) => (
                    <tr key={key}>
                      <td>{key}</td>
                      <td>{money(value, key.slice(2))}</td>
                      <td>
                        {money(report.candidate.residuals[key], key.slice(2))}
                      </td>
                    </tr>
                  ),
                )}
              </tbody>
            </table>
          </div>
          {!!report.changes.length && (
            <>
              <div className="grid">
                <table>
                  <thead>
                    <tr>
                      <th>Record</th>
                      <th>Baseline</th>
                      <th>Candidate</th>
                    </tr>
                  </thead>
                  <tbody>
                    {report.changes.map((r) => (
                      <tr key={r.id}>
                        <td>
                          {r.id} · {r.currency}
                        </td>
                        {leg(r.before, r.currency)}
                        {leg(r.after, r.currency)}
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
              <div className="row">
                {[-100, 100].map((d) => (
                  <button
                    key={d}
                    disabled={
                      d < 0 ? !offset : offset + d >= report.changedRecords
                    }
                    onClick={() => load(report.run, report.version, offset + d)}
                  >
                    {d < 0 ? "Previous" : "Next"}
                  </button>
                ))}
              </div>
            </>
          )}
          <p>
            Review the policy in Reconcile. Restoring a version and running it
            against live records are separate actions.
          </p>
        </>
      )}
    </>
  );
}
