# UI/UX redesign · handoff

> Historical UI handoff. The AGPL migration replaced License with About and updates, and updated the permanent smoke driver and guide. See [current verification](PROGRESS.md).

## State

- Baseline: original desktop prototype.
- Pass 1: design tokens and all screens.
- Pass 2: command bar, workflow navigation, page composition.
- Pass 3: task-oriented navigation and guidance.
- Pass 4: sidebar shell, page tabs, drawers, modal wizard (uncommitted).
- Pass 5 (this one): exact sidebar composition, icons, project dropdown,
  Overview, expandable groups, contextual Evidence (uncommitted).
- Next step: owner review. Known blocker: the read-only smoke driver still
  targets old navigation labels (see “Blocker”).

## Allowlist (owner-approved)

Editable, presentation only:

- `src/style.css` — whole file.
- `src/main.tsx` — JSX of the shell, page containers and screen markup.
  No change to `request`/`task`/`commit`/`run`/`refresh`/`enter`/`download`/`navigate`
  semantics, op names, form field names, money helpers or command order.
- Screen modules restyled: `ImportPanel.tsx`, `Queue.tsx`, `Evidence.tsx`,
  `Reports.tsx`, `Replay.tsx`, `Flow.tsx`, `License.tsx`, `Guide.tsx`,
  `Combinations.tsx`, `Statements.tsx`.
- `src/assets/*` — owner logo kit; `index.html` — meta and favicon only.
- `docs/UIUX_PROGRESS.md` — this file.

Read-only always: `src-tauri/**`, `core/**`, `arithfold/**`, `tests/**`,
`tools/**`, `package.json`, `tsconfig.json`, `src-tauri/tauri.conf.json`,
`web-dist/**`, other docs.

## Composition (this pass)

Persistent left sidebar:

| Area | Item |
| --- | --- |
| Head | Compact Arithfold brand; active project dropdown; Import records button |
| Main | Overview · Records (Transactions, Balances) · Reconciliation (Matching, Review Queue, Historical Replay) · Reports · Audit History |
| Bottom | Settings · Help |

- The project dropdown lists projects, then Manage projects, Project settings
  and New project. Manage projects opens Projects; settings opens Settings.
- Import records opens the existing wizard in a modal. It is the only primary
  action in the sidebar and is disabled without an open, unarchived project.
- Records and Reconciliation are expandable groups. The parent toggles the
  group, shows `aria-expanded`, rotates its chevron, and keeps an active colour
  when a child is current. The current child gets `aria-current`.
- Every primary item has an inline outline SVG icon. Child items use smaller
  icons in the same style. Stroke 1.6, 24 viewBox, currentColor.
- States: active (`aria-current` plus lime bar), hover, `:focus-visible` ring,
  expanded and collapsed chevron. Disabled items dim but stay in place.
- Top bar: current page name, Archived/Finalized tag, reporting period, page
  actions (Export CSV on Transactions; Matching rule and Decision by ID on
  Matching; Reverse decision on Audit History; New project on Projects),
  cancel, Offline badge. No navigation is repeated there.
- Page body starts with content. There is no page title block, no descriptive
  banner and no global next-step band.

## Page content

| Screen | Content |
| --- | --- |
| Overview | Existing view summary only: records, outstanding, import issues, run, period status, snapshot count. One state-derived next action. Last five audit events. |
| Transactions | Search/outstanding toolbar, advanced filters and columns popover, table, source drawer with correction form. Export CSV in the top bar. |
| Balances | Statement proof, statement table, statement controls, signed totals. |
| Matching | Rule status, Evidence, Preview, Run, the existing decision-by-ID drawer, results and components, manual allocation. |
| Review Queue | Queue filter, gross totals, outstanding list, decision panel. Inspector has Open evidence. |
| Historical Replay | Existing frozen-run comparison. |
| Reports | Period close, saved snapshots, filters, snapshot preview, export format dropdown. |
| Audit History | Search and action filter, event table, event drawer with Open evidence, reversal drawer. |
| Settings | Appearance (Light/Dark), project identity and period, backup, delete, license, updates, recovery. Works without an open project. |
| Projects | Project list with Open, Configure and Archive/Restore; New project dialog; Restore backup; demo section. |
| Help | Existing guide in a drawer. |

## Relocated controls → behavior

| Control | Was | Now | Effect |
| --- | --- | --- | --- |
| Evidence | Top-level screen / Reconciliation view | Right drawer opened from Matching, a queue inspector or an audit event | Same `Evidence` component and ops |
| Theme | Top bar toggle | Settings → Appearance | Same `theme` state and `localStorage` key |
| License | Top-level page | Settings panel | Same `License` component |
| Rule options | Matching detail panel | Right drawer | Same `publish`/`revert`/preview handlers |
| Decision by ID | Matching disclosure | Right drawer from the top bar | Same `review` op and fields |
| Import | Page or modal over Records | Modal wizard from the sidebar | Same `ImportPanel` |

No `invoke` name, argument, order, confirmation or error path changed. No money
value is parsed as a JavaScript number.

## Blocker: read-only smoke driver labels

`src-tauri/tests/smoke.js` is read-only and drives the UI by button text. It
starts with `click("Guide")` and later uses `License`, `Reconcile`, `History`,
`Import`, `Save XLSX` and `Save PDF`. This composition has no such navigation
items: Help opens the guide, License and theme live in Settings, Matching is a
child of Reconciliation, History is Audit History, Import is a sidebar action,
and export uses a dropdown. The observed harness run stops at the first click
with `Native bank journey: Error: Timeout` and 0 of 16 frames. This is a
test-label break, not lost functionality. Fixing it needs an approved edit to
the read-only driver; `src-tauri/**` and `tools/**` were not changed.

## Verification

- `npx tsc --noEmit` passes.
- `npx vite build --outDir web-dist` passes; native `cargo build -p arithfold`
  passes.
- Real app on isolated Xvfb `:99` with the synthetic project; reviewed
  screenshots at 1280 × 800 in light and dark:
  - Projects with no project and with a project.
  - Project dropdown (project list, Manage projects, Project settings,
    New project).
  - Record group expanded and collapsed.
  - Overview summary, next action and recent activity.
  - Transactions, Balances, Matching, Review Queue, Audit History.
  - Queue inspector and the Evidence drawer opened from it.
  - Settings with Appearance and license; Help drawer; light theme.

## Not verified

- `tools/visual.mjs` cannot complete for the label reason above; it was run and
  fails at the first click.
- 1920 px layout, 200 % zoom, screen reader, keyboard-only traversal, focus trap
  in drawers and Escape handling. Windows and macOS rendering.
- OS file dialogs.
- Finalize, export, import completion and reversal were not re-run after this
  visual pass; their markup is unchanged apart from placement and the export
  dropdown.
- `docs/GUIDE.md` still says “Go to Reconcile” and treats Evidence as a screen.
  It is read-only under the allowlist.

## Open non-UI defects (reported, not fixed)

- `npm run build` fails after a successful bundle when `cargo metadata --offline`
  cannot resolve the local registry; a missing `web-dist/THIRD-PARTY.txt` then
  makes the license panel report “Inventory unavailable”.
- Vite empties `web-dist` on every build, so notices must be regenerated before
  the Tauri binary embeds the frontend.

## Integration retest after handoff

- Fixed Settings disabled without a project and stale reversal / contextual drawers surviving navigation. No command or layout changes.
- Project-local `CARGO_HOME=$PWD/.local/cargo` resolved the offline inventory (349 packages, zero text gaps). Production frontend and debug desktop builds passed; 50 Rust tests, format, Clippy and Node inventory passed.
- Isolated native test build using the same frontend and a temporary navigation-aware driver: 1280×720 and 1920×1080, both themes, 32 frames. Exercised import, review, replay, evidence, split, reversal, close/reopen, CSV content, report format selection, statement checks and receivables. OS save dialogs and Windows remain unverified. Original read-only driver still targets old labels.
