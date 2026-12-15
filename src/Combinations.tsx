import { useState } from "react";
type Result = {
  status: string;
  count: number;
  currency: string;
  reason: string;
  states: number;
  items: { left: number[]; right: number[]; total: string }[];
};
type Props = {
  ar: boolean | null;
  search: (record: number, by: string, offset: number) => Promise<Result>;
  task: (fn: () => Promise<void>) => Promise<void>;
  money: (v: string, c: string) => string;
};
export function Combinations({ ar, search, task, money }: Props) {
  const [result, set] = useState<Result>();
  const [record, pick] = useState("");
  const [by, scope] = useState("ref");
  const [offset, page] = useState(0);
  const load = (start: number) =>
    task(async () => {
      const found = await search(Number(record), by, start);
      set(found);
      page(start);
    });
  return (
    <details>
      <summary>Find balanced groups</summary>
      <p>
        Search outstanding items sharing a reference or date, direction and
        currency. Up to eight on each side. Equal totals do not identify the
        correct links or authorize posting.
      </p>
      <form
        onSubmit={(e) => {
          e.preventDefault();
          void load(0);
        }}
      >
        <label>
          Outstanding record ID
          <input
            name="focusRecord"
            pattern="[1-9][0-9]*"
            required
            value={record}
            onChange={(e) => {
              pick(e.target.value);
              set(undefined);
            }}
          />
        </label>
        <label>
          Same
          <select
            value={by}
            onChange={(e) => {
              scope(e.target.value);
              set(undefined);
            }}
          >
            <option value="ref">Reference</option>
            <option value="day">Date</option>
          </select>
        </label>
        <button>Find combinations</button>
      </form>
      {result && (
        <>
          <p role="status">
            {result.status} · {result.reason} · {result.count} alternatives
            found · {result.states} states checked
          </p>
          {result.status === "LIMITED" && (
            <p>
              Incomplete search. Other combinations may exist. Check source
              evidence manually.
            </p>
          )}
          {!!result.items.length && (
            <div className="grid">
              <table>
                <thead>
                  <tr>
                    <th>{ar ? "Invoice IDs" : "Bank IDs"}</th>
                    <th>{ar ? "Payment / credit IDs" : "Ledger IDs"}</th>
                    <th>Each side</th>
                  </tr>
                </thead>
                <tbody>
                  {result.items.map((item, i) => (
                    <tr key={i}>
                      <td>{item.left.join(", ")}</td>
                      <td>{item.right.join(", ")}</td>
                      <td>
                        {result.currency} {money(item.total, result.currency)}
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          )}
          {result.count > 25 && (
            <div className="row">
              <button disabled={offset === 0} onClick={() => load(offset - 25)}>
                Previous groups
              </button>
              <button
                disabled={offset + 25 >= result.count}
                onClick={() => load(offset + 25)}
              >
                Next groups
              </button>
            </div>
          )}
        </>
      )}
    </details>
  );
}

export type Conversion = {
  fx: {
    base: string;
    quote: string;
    day: string;
    rate: string;
    evidence: string;
    policy: string;
  };
  amounts: [string, string];
  preRound: string;
  denominator: string;
  difference: string;
};
type Preview = Conversion & { remaining: [string, string]; checksum: string };
type Terms = {
  left: number;
  right: number;
  amount: string;
  fx: Conversion["fx"];
};

export function ConversionProof({
  proof,
  money,
}: {
  proof: Conversion;
  money: Props["money"];
}) {
  const { fx, amounts, preRound, difference, denominator } = proof;
  return (
    <div>
      <strong>
        {fx.base} {money(amounts[0], fx.base)} → {fx.quote}{" "}
        {money(amounts[1], fx.quote)}
      </strong>
      <p>
        {fx.day} · {fx.rate} {fx.quote} per {fx.base} · {fx.evidence}
      </p>
      <p className="hint">
        {fx.policy} · In {fx.quote} minor units: before rounding {preRound}/
        {denominator}; posted minus exact {difference}/{denominator}.
      </p>
    </div>
  );
}

export function FxAllocation({
  preview,
  confirm,
  task,
  money,
}: Pick<Props, "task" | "money"> & {
  preview: (terms: Terms) => Promise<Preview>;
  confirm: (
    data: Terms & { expected: string; reason: string },
  ) => Promise<void>;
}) {
  const [review, setReview] = useState<{ terms: Terms; proof: Preview }>();
  return (
    <details>
      <summary>Documented FX</summary>
      <p>
        Use a supplied exchange rate for one invoice and one payment. Preview
        does not post either leg.
      </p>
      <form
        onInput={() => setReview(undefined)}
        onSubmit={(event) => {
          event.preventDefault();
          const fields = new FormData(event.currentTarget);
          const field = (key: string) => String(fields.get(key) ?? "").trim();
          const terms = {
            left: Number(field("left")),
            right: Number(field("right")),
            amount: field("amount"),
            fx: {
              base: field("base").toUpperCase(),
              quote: field("quote").toUpperCase(),
              rate: field("rate"),
              day: field("day"),
              evidence: field("evidence"),
              policy: "half-even-v1",
            },
          };
          setReview(undefined);
          void task(async () =>
            setReview({ terms, proof: await preview(terms) }),
          );
        }}
      >
        <div className="form-grid">
          <label>
            Invoice ID
            <input name="left" required pattern="[1-9][0-9]*" />
          </label>
          <label>
            Payment ID
            <input name="right" required pattern="[1-9][0-9]*" />
          </label>
          <label>
            Invoice minor units
            <input name="amount" required pattern="[0-9]+" />
          </label>
          <label>
            Invoice currency
            <input name="base" required pattern="[A-Za-z]{3}" />
          </label>
          <label>
            Payment currency
            <input name="quote" required pattern="[A-Za-z]{3}" />
          </label>
          <label>
            Payment units per invoice unit
            <input name="rate" required inputMode="decimal" />
          </label>
          <label>
            Rate date
            <input name="day" required type="date" />
          </label>
          <label>
            Rate source
            <input name="evidence" required maxLength={512} />
          </label>
        </div>
        <button>Preview conversion</button>
      </form>
      {review && (
        <form
          onSubmit={(event) => {
            event.preventDefault();
            const reason = String(
              new FormData(event.currentTarget).get("fxReason") ?? "",
            ).trim();
            void confirm({
              ...review.terms,
              expected: review.proof.checksum,
              reason,
            });
          }}
        >
          <ConversionProof proof={review.proof} money={money} />
          <p>
            Remaining after confirmation: invoice #{review.terms.left}{" "}
            {review.proof.fx.base}{" "}
            {money(review.proof.remaining[0], review.proof.fx.base)} · payment #
            {review.terms.right} {review.proof.fx.quote}{" "}
            {money(review.proof.remaining[1], review.proof.fx.quote)}
          </p>
          <label>
            Confirmation reason
            <input name="fxReason" required maxLength={512} />
          </label>
          <button>Confirm conversion</button>
        </form>
      )}
    </details>
  );
}
