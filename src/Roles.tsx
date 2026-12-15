const names: Record<string, string> = {
  B: "Bank",
  L: "Ledger",
  I: "Invoice",
  P: "Payment",
  C: "Credit note",
  S: "Sale",
  F: "Fee",
  R: "Refund",
  D: "Deposit",
};
export const role = (code: string) => names[code] ?? code;
export function Roles({ ar, payout }: { ar: boolean | null; payout: boolean }) {
  return (
    <>
      {(ar === null
        ? Object.keys(names)
        : payout
          ? ["S", "F", "R", "D"]
          : ar
            ? ["I", "P", "C"]
            : ["B", "L"]
      ).map((code) => (
        <option key={code} value={code}>
          {role(code)}
        </option>
      ))}
    </>
  );
}
