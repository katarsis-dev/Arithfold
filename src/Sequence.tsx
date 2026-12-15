import { useState } from "react";
import { Breakdown, type Score } from "./Weighted";
export type RuleEvidence = {
  version: number;
  reason: string;
  key: string | null;
  days: number;
  tolerance: string;
  proposed: string | null;
  score: Score | null;
};
export function RuleProof({ items }: { items: RuleEvidence[] }) {
  return (
    <>
      {items.map((e) => (
        <span key={e.version}>
          <br />v{e.version} · {e.reason} · window {e.days} days / {e.tolerance}{" "}
          minor{e.key && ` · ${e.key}`} ·{" "}
          {e.proposed === null ? "Excluded" : `Candidate ${e.proposed} minor`}
          {e.score && <Breakdown score={e.score} />}
        </span>
      ))}
    </>
  );
}

type Version = {
  id: number;
  config: {
    sequence?: number[];
    weighted?: { currency: string; minimum: number };
    conditions?: { currency: string; minimum_minor: string };
    reference?: boolean;
    movement?: boolean;
    text: boolean;
    days: number;
    tolerance: string | number;
  };
};
function describe(c: Version["config"]) {
  const keys = c.weighted
    ? `weighted ${c.weighted.currency} ≥ ${c.weighted.minimum}`
    : [
        c.reference !== false && "reference",
        c.movement !== false && "amount/date",
        c.text && "note",
      ]
        .filter(Boolean)
        .join(" + ");
  return `${keys} · ${c.days} days · ${c.tolerance} minor${c.conditions ? ` · ${c.conditions.currency} ≥ ${c.conditions.minimum_minor}` : ""}`;
}
export function Sequence({
  versions,
  submit,
}: {
  versions: Version[];
  submit: (ids: number[], publish: boolean) => void;
}) {
  const available = versions.filter((v) => !v.config.sequence);
  const [open, toggle] = useState(!!versions[0].config.sequence);
  const [order, change] = useState<number[]>(
    versions[0].config.sequence ?? [0, 0],
  );
  if (available.length < 2)
    return <p className="hint">Publish a second rule to combine versions.</p>;
  const invalid = order.includes(0) || new Set(order).size !== order.length;
  return (
    <>
      <button type="button" aria-expanded={open} onClick={() => toggle(!open)}>
        Compose versions
      </button>
      {open && (
        <form
          onSubmit={(e) => {
            e.preventDefault();
            if (!invalid)
              submit(
                order,
                (e.nativeEvent as SubmitEvent).submitter?.getAttribute(
                  "value",
                ) === "publish",
              );
          }}
        >
          <p className="hint">
            Review only. Earlier rules rank first. All versions see the same
            outstanding amounts. Competing links stay visible as conflicts; no
            version can post.
          </p>
          {order.map((v, i) => (
            <label key={i}>
              Rule {i + 1}
              <select
                required
                name={`version${i + 1}`}
                value={v || ""}
                onChange={(e) =>
                  change(
                    order.map((n, j) => (j === i ? Number(e.target.value) : n)),
                  )
                }
              >
                <option value="">Select a version</option>
                {available.map(({ id, config }) => (
                  <option
                    key={id}
                    value={id}
                    disabled={order.includes(id) && id !== v}
                  >
                    v{id} · {describe(config)}
                  </option>
                ))}
              </select>
            </label>
          ))}
          {order.length < Math.min(4, available.length) && (
            <button type="button" onClick={() => change([...order, 0])}>
              Add version
            </button>
          )}
          {order.length > 2 && (
            <button type="button" onClick={() => change(order.slice(0, -1))}>
              Remove last version
            </button>
          )}
          <button disabled={invalid}>Test sequence</button>
          <button disabled={invalid} value="publish">
            Publish sequence
          </button>
        </form>
      )}
    </>
  );
}
