import { useState, type ReactNode } from "react";
import { role } from "./Roles";
type Batch = {
  batch: string;
  currency: string;
  members: { id: number; role: string; amount: string }[];
  count: number;
  gross: string;
  fees: string;
  expectedFee?: string;
  feeStatus?: string;
  refunds: string;
  net: string;
  deposits: string;
  variance: string;
  issue: string | null;
  multiple: boolean;
  checksum: string;
};
type Input = Record<string, unknown>;
type Props = {
  money: (n: string, c: string) => string;
  task: (fn: () => Promise<void>) => Promise<void>;
  preview: (record: number) => Promise<Batch>;
  confirm: (data: Input) => Promise<void>;
  links: (submit: (data: Input) => void) => ReactNode;
};
export function Payout({ money, task, preview, confirm, links }: Props) {
  const [result, set] = useState<{ record: number; batch: Batch }>();
  const batch = result?.batch;
  const amount = (n: string) =>
    batch && `${batch.currency} ${money(n, batch.currency)}`;
  const submit = (data: Input) => {
    if (result)
      void confirm({
        ...data,
        record: result.record,
        expected: result.batch.checksum,
      });
  };
  return (
    <>
      <p>
        Enter any outstanding record ID to check its payout reference. Use the
        settlement statement to verify every deduction before confirming.
      </p>
      <form
        onInput={() => set(undefined)}
        onSubmit={(e) => {
          e.preventDefault();
          const record = Number(
            new FormData(e.currentTarget).get("payoutRecord"),
          );
          set(undefined);
          void task(async () => set({ record, batch: await preview(record) }));
        }}
      >
        <label>
          Record ID
          <input required pattern="[1-9][0-9]*" name="payoutRecord" />
        </label>
        <button>Review payout</button>
      </form>
      {batch && (
        <>
          <h3>
            Batch {batch.batch} · {batch.count} records
          </h3>
          <p>
            Sales {amount(batch.gross)} − fees {amount(batch.fees)} − refunds{" "}
            {amount(batch.refunds)} = {amount(batch.net)}
          </p>
          <p>
            Deposits {amount(batch.deposits)} ·{" "}
            <strong>Variance {amount(batch.variance)}</strong>
          </p>
          {batch.expectedFee && (
            <p>
              Expected fee {amount(batch.expectedFee)} · observed{" "}
              {amount(batch.fees)} · {batch.feeStatus}
            </p>
          )}
          {batch.count > batch.members.length && (
            <p>Showing the first {batch.members.length} records.</p>
          )}
          <div className="grid">
            <table>
              <thead>
                <tr>
                  <th>ID</th>
                  <th>Source role</th>
                  <th>Outstanding</th>
                </tr>
              </thead>
              <tbody>
                {batch.members.map((m) => (
                  <tr key={m.id}>
                    <td>{m.id}</td>
                    <td>{role(m.role)}</td>
                    <td>{amount(m.amount)}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
          {batch.issue ? (
            <p role="status">{batch.issue} No adjustment posted.</p>
          ) : batch.multiple ? (
            <>
              <p>
                Identify each sale link explicitly. The links must cover this
                entire batch.
              </p>
              {links(submit)}
            </>
          ) : (
            <form
              onSubmit={(e) => {
                e.preventDefault();
                submit({
                  reason: new FormData(e.currentTarget).get("payoutReason"),
                });
              }}
            >
              <label>
                Evidence for all links
                <input name="payoutReason" required maxLength={512} />
              </label>
              <button>Confirm payout</button>
            </form>
          )}
        </>
      )}
    </>
  );
}
