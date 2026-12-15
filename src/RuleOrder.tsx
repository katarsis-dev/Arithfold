export type Scope = { currency: string; minimum_minor: string };
const orders = [
  "reference,money,text",
  "money,reference,text",
  "text,reference,money",
  "reference,text,money",
  "money,text,reference",
  "text,money,reference",
];
export function RuleOrder({
  steps,
  conditions,
}: {
  steps?: string[];
  conditions?: Scope;
}) {
  const keys =
    steps?.filter((k) => ["reference", "money", "text"].includes(k)) ?? [];
  const initial = orders.find(
    (order) =>
      order
        .split(",")
        .filter((k) => keys.includes(k))
        .join(",") === keys.join(","),
  );
  return (
    <>
      <label>
        Candidate priority
        <select name="priority" defaultValue={initial}>
          {orders.map((order) => (
            <option key={order} value={order}>
              {order
                .replace("money", "amount/date")
                .replace("text", "note")
                .split(",")
                .join(" → ")}
            </option>
          ))}
        </select>
      </label>
      <p className="hint">
        Only enabled keys apply. First matching key ranks candidates; competing
        links still block automatic posting.
      </p>
      <label>
        Limit to currency
        <input
          name="ruleCurrency"
          pattern="[A-Za-z]{3}"
          placeholder="All currencies"
          defaultValue={conditions?.currency}
        />
      </label>
      <label>
        Minimum absolute outstanding · minor units
        <input
          name="minimumMinor"
          pattern="[0-9]+"
          placeholder="No minimum"
          defaultValue={conditions?.minimum_minor}
        />
      </label>
      <p className="hint">
        A minimum requires a currency. Turn off automatic confirmation before
        limiting scope.
      </p>
    </>
  );
}
export function orderDraft(q: Record<string, string>) {
  if (q.weighted) return { steps: ["weighted"] };
  const enabled = new Set([
    q.reference && "reference",
    q.movement && "money",
    q.text && "text",
  ]);
  return {
    steps: q.priority.split(",").filter((k) => enabled.has(k)),
    conditions:
      q.ruleCurrency || q.minimumMinor
        ? {
            currency: q.ruleCurrency.trim().toUpperCase(),
            minimum_minor: q.minimumMinor || "0",
          }
        : undefined,
  };
}
