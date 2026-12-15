import { useState, type ReactNode } from "react";
type Parts = {
  identifier: number;
  party: number;
  date: number;
  amount: number;
  minimum: number;
};
export type Weights = Parts & { currency: string };
export type Score = Parts & { total: number };
export function Breakdown({ score: s }: { score: Score }) {
  return (
    <span>
      <br />
      Score {s.total}/100 · minimum {s.minimum} · Identifier {s.identifier} ·
      Counterparty {s.party} · Amount {s.amount} · Date {s.date}
    </span>
  );
}
export function RuleKeys({
  initial,
  children,
}: {
  initial?: Weights;
  children: ReactNode;
}) {
  const [weighted, choose] = useState(!!initial);
  return (
    <>
      <label>
        <input
          type="checkbox"
          name="weighted"
          checked={weighted}
          onChange={(e) => choose(e.target.checked)}
        />
        Weighted review
      </label>
      {weighted ? (
        <>
          <p className="hint">
            Review only. Amount and date earn their points inside both windows
            below. Reference and counterparty (Note if unmapped) use shared character pairs
            after Unicode, case and punctuation normalization. Missing text
            earns zero. Points are not probabilities.
          </p>
          <div className="form-grid">
            <label>
              Currency
              <input
                name="scopeCurrency"
                required
                pattern="[A-Za-z]{3}"
                defaultValue={initial?.currency}
                placeholder="USD"
              />
            </label>
            <label>
              Minimum score
              <input
                name="minimumScore"
                type="number"
                required
                min={1}
                max={100}
                defaultValue={initial?.minimum ?? 75}
              />
            </label>
            {(
              [
                ["identifier", "Reference", 40],
                ["party", "Counterparty", 30],
                ["amount", "Amount", 20],
                ["date", "Date", 10],
              ] as const
            ).map(([key, label, points]) => (
              <label key={key}>
                {label} points
                <input
                  name={key + "Points"}
                  type="number"
                  required
                  min={0}
                  max={100}
                  defaultValue={initial?.[key] ?? points}
                />
              </label>
            ))}
          </div>
          <p className="hint">
            The four weights must total 100. Only records in the selected
            currency are scored.
          </p>
        </>
      ) : (
        children
      )}
    </>
  );
}
export function weightedDraft(q: Record<string, string>) {
  return q.weighted
    ? {
        currency: q.scopeCurrency.trim().toUpperCase(),
        identifier: Number(q.identifierPoints),
        party: Number(q.partyPoints),
        amount: Number(q.amountPoints),
        date: Number(q.datePoints),
        minimum: Number(q.minimumScore),
      }
    : undefined;
}
