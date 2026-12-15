export type Statement = {
  currency: string;
  count: number;
  net: string;
  opening: string | null;
  closing: string | null;
  difference: string | null;
  reason: string | null;
};
export function Statements({
  items,
  money,
}: {
  items: Statement[];
  money: (n: string, c: string) => string;
}) {
  return (
    <>
      <h2>Bank statement check</h2>
      <p>
        Period bank movements only. Opening items and ledger rows are excluded.
        Difference = opening + net movements − closing. A zero difference does
        not resolve unmatched records.
      </p>
      {items.length === 0 ? (
        <p>Unavailable · no bank movements or balances</p>
      ) : (
        <div className="grid">
          <table>
            <thead>
              <tr>
                {[
                  "Currency",
                  "Opening",
                  "Net movements",
                  "Closing",
                  "Difference",
                  "Evidence",
                ].map((h) => (
                  <th key={h}>{h}</th>
                ))}
              </tr>
            </thead>
            <tbody>
              {items.map((s) => {
                const display = (n: string | null) =>
                  n === null ? "Unavailable" : money(n, s.currency);
                return (
                  <tr key={s.currency}>
                    <td>{s.currency}</td>
                    <td>{display(s.opening)}</td>
                    <td>
                      {display(s.net)} ({s.count})
                    </td>
                    <td>{display(s.closing)}</td>
                    <td data-difference={s.currency}>
                      {display(s.difference)}
                    </td>
                    <td>{s.reason ?? "—"}</td>
                  </tr>
                );
              })}
            </tbody>
          </table>
        </div>
      )}
    </>
  );
}
