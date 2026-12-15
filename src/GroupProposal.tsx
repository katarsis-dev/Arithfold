export type Proposal = {
  currency: string;
  total: string;
  legs: { id: number; amount: string; remaining: string }[];
};

export function GroupProposal({
  proposal,
  money,
}: {
  proposal?: Proposal;
  money: (value: string, currency: string) => string;
}) {
  if (!proposal) return null;
  const { currency, total, legs } = proposal;
  return (
    <div>
      <strong>
        Group proposal · {currency} {money(total, currency)}
      </strong>
      <p className="hint">
        Review only. Amounts per record, not confirmed links. Pair alternatives
        below are not additive.
      </p>
      {legs.map((leg) => (
        <div key={leg.id}>
          Record {leg.id} · {money(leg.amount, currency)} · would leave{" "}
          {money(leg.remaining, currency)}
        </div>
      ))}
    </div>
  );
}
