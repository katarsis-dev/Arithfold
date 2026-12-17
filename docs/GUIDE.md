# Arithfold · bank reconciliation

Development build for synthetic data. No posting, payments, fraud determination or certification. The bank workflow runs offline. A clean installation has not yet been validated.

## Six-record walkthrough

No spreadsheet needed. Try finding the transfer that appears in both the bank statement and the ledger.

1. On **Projects**, choose **Open fresh demo** under **Demo projects**. If you already have a project open, use the project menu → **Manage projects** first. Each demo creates a separate example project.
2. Go to **Records → Transactions**. Look for the bank entries (B) and ledger entries (L).
3. Choose **Matching → Preview**. Expect one automatic group, one group for review and one unmatched item. Preview leaves balances alone.
4. Select **Run reconciliation**. Under **Evidence → Run groups → Show evidence**, compare the duplicate entries. In **Records**, the matched transfer has 0.00 remaining. Four records are still open.
5. In **Reports**, enter a reason such as “Demo”, choose **Finalize snapshot** and select **Outstanding only**. Save a CSV, XLSX or PDF under a new name. Finalizing records the open items; it does not resolve them.

For other examples, go back to **Projects**. Choose **Receivables demo** for invoices and payments or **Payout demo** for sales, fees and refunds.

If you got stuck, tell us which step you reached and what you expected. [Copy the feedback questions](feedback.txt) or [open an issue](https://github.com/katarsis-dev/Arithfold/issues/new/choose). Do not share financial files or personal details.

## Supported formats

CSV and TSV — UTF-8 or Windows-1252. Select comma, semicolon or tab. Confirm the one-based header row and decimal mark. Use YYYY-MM-DD, DD/MM/YYYY or MM/DD/YYYY consistently.

XLSX — select one worksheet and header row. Use values, not formulas or macros. For numeric dates select Excel serial (1900 calendar). Export unsupported workbooks to plain values or UTF-8 CSV first.

Limits — 32 MiB per input, up to 200,000 data rows. Workbook expansion limits also apply. PDF and image input and OCR are not supported in this build. Use separate projects for bank, receivables and payout workflows.

Currencies — JPY uses zero decimals; KWD three; USD, EUR, IDR, GBP, AUD, CAD, SGD, MYR, CHF, CNY and INR two. Extra precision is rejected, not silently rounded. Do not combine currencies.

## Import and opening items

Create a separate project per entity and account. Set the period. In Import choose the source, map date, currency and either amount or debit/credit. Keep makes debit positive; Invert makes credit positive. Verify both sides use the same direction by checking known movements. A mapping preset does not restore trust or sign choices.

Use a shared trusted namespace only for genuine transaction IDs issued under the same scheme on both sides. Leave it empty for a generic memo. Confirm sampled amounts and issue counts in Preview before approval. Inspect quarantined rows under Evidence. Do not import the same file twice.

For opening items provide the outstanding amount and original identifier. If supplied, original amount must have the same sign and cover the residual. Do not duplicate a prior item already in the project. In Balances, save the bank statement opening and closing figures together with the currency and a source reference. Each save replaces both figures for this period; leave unknown figures blank. Compare the signed difference with the statement and inspect any quarantined rows before relying on the calculation. Missing opening or closing balances mean the balance check is unavailable, not zero.

## Test a policy

In Reconcile, expand Configure candidate keys. Enter whole calendar days and a tolerance in minor units (1 means one cent in USD, one yen in JPY). Test draft changes no records. Both settings default to zero. A positive value makes the entire policy review-only. Check differences before allocating; Arithfold does not post adjustments. Publish policy creates a version. Restore as new version copies a previous configuration without reversing any decisions. Preview and Run reconciliation always use the published policy.

## Decisions and corrections

Publish the exact rule in Reconcile only when the workflow is ready. A run uses the current published version. Limited means evaluation was bounded; do not assume uniqueness. Review allocations against the remaining signed amount on each side. Never force unrelated rows to balance.

A review note or resolution does not allocate money. Reverse an incorrect decision before correcting a confirmed amount. The reversing allocation retains the original decision. Rerun after corrections or imports. View older run IDs in Evidence and actions in History.

## Split and trace

After saving a run, open Find balanced groups. Enter an outstanding record ID and choose a date or reference block. The search compares same-currency and same-direction subsets up to eight per side. LIMITED means the search did not finish within its neighbor or state budget. Alternatives are not confirmations. Confirm only independently verified links.

In History choose Review reversal. Check the listed decision IDs and signed before/after residuals, then Record reversal or Cancel reversal. If balances change, repeat the review.

In Reconcile, enter a bank ID, ledger ID and signed minor units. Add link to distribute a movement across rows or connect several movements. Use one direction and currency per connected group. All links save together or none do. In History, reversing any decision from the split appends reversing entries for every link in that group.

In Evidence, open a run group and choose Trace next to a record. Solid links are confirmed. Dashed links are original proposals, conflicts or reversed allocations. The starting residual is frozen before the run. Net allocated and remaining include decisions and reversals associated with that run only. Link filters never change the totals. Select either endpoint to read the source. The table under the diagram provides the same links by keyboard.

## Replay a saved bank run

Replay → choose a run and candidate version → Compare frozen run. This compares engine decisions against the same original open records, not later corrections or manual allocations. A changed group can affect several records. Inspect the old and new IDs, amounts and reasons. Coverage counts automatically covered open records, not correct decisions. Discard comparison changes nothing. To use a previous policy, explicitly restore it in Reconcile, preview current records and decide whether to run.

## Statement checks

In Balances, record opening and closing bank balances by currency with a source note. The difference is opening plus net period bank movements minus closing. Opening outstanding items and ledger rows are not movements. Missing evidence is unavailable. A zero difference does not close outstanding items. Reports freeze controls at finalization. For each selected currency, the full-period controls appear once on the first matching CSV or workbook row and on the final PDF control pages, not as totals of filtered rows.

## Exports and recovery

Export all CSV uses current records. Reports use frozen records from a specific period, with optional currency, source and outstanding filters. Exported monetary values are signed integer minor units. Import CSV monetary columns as text to avoid spreadsheet rounding. Finalization records the state, not proof of full reconciliation.

Use Settings to save a verified backup before upgrades or destructive changes. In Projects choose Restore backup as new project. Compare counts, residuals and the latest snapshot before retiring the previous project. A failed restore must not replace the original. If a file exists choose another destination on a local drive.

Protect local project files, exports and backups with OS permissions and disk encryption. Arithfold does not promise encryption or secure deletion. Do not share source files for troubleshooting. Settings shows open-source terms, third-party notices, a diagnostics preview and manual update verification.


