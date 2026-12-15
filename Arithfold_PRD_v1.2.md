# Arithfold — Product Requirements Document
**Zerolab · V1.2 · Commercial V1 · Owner-controlled requirements**

This document replaces all previous Arithfold product requirements and architectural permissions. Every requirement and acceptance gate is mandatory. Changes to scope, architecture, platform, financial policy or acceptance thresholds require explicit product-owner approval. Arithfold is a commercial product, not an experiment, prototype or research project.

## 1. Product objective

Deliver a professional, paid, installable financial reconciliation studio that processes heterogeneous financial records entirely on customer hardware, resolves complex allocations, supports reviewable decisions and automates recurring workflows. The product must be commercially competitive in functionality, UI quality, reliability, installation and maintenance, without recurring cloud or inference costs. Windows is the primary commercial platform; Linux is secondary. Zerolab is the publisher; Arithfold is the independent product name.

## 2. Users and jobs to be done

| Persona | Primary job | Success outcome |
|---|---|---|
| Bookkeeper / accountant (primary) | Reconcile bank statements and internal records for a period | Reviewable matches, outstanding items, and a defensible closing report |
| Finance operations / e-commerce (primary) | Trace payouts, refunds and fees across exports | Explain net settlement differences and missing transactions |
| AR/AP specialist | Match invoices, collections, supplier payments and credits | Accurate open balances, partial payments and exceptions |
| Procurement analyst | Compare PO lines, receipts and invoices | Identify quantity/price mismatches before approval |
| Accounting firm / consultant | Repeat workflows across clients without exposing data | Portable configurations, isolated projects and repeatable exports |
| Reviewer / auditor | Inspect evidence and reproduce results | Source-linked records, decisions and immutable run snapshots |

V1 is a single-user local application with review and approval actions. A reviewer persona does not imply enterprise RBAC, independent identity verification, remote collaboration, or legally certified audit controls.

## 3. Scope

All FR01–FR42 are required: C = core, F = flagship, R = release-enabling. Milestones do not reduce final scope. No partial milestone is full V1 or authorized for sale.

**Out of V1:** cloud backend, bank credentials/open banking live sync, mandatory external LLM, payment execution, posting journal entries to ERP, tax filing, full accounting/general-ledger replacement, payroll, multi-user remote collaboration, marketplace for templates, public plugin marketplace, arbitrary native plugin execution, payment processor integration, commercial website, publishing without owner approval. No compliance certification, fraud determination, or universal support for arbitrary documents is promised.

## 4. Operational use cases

| ID | Inputs | Workflow and required outcome |
|---|---|---|
| UC01 Bank | Bank statement + ledger; opening/closing balances if available | Match debits/credits; identify outstanding and timing items; explain balance difference where balances are supplied |
| UC02 Invoice/payment | Invoice, credit note, bank/payment records | Match one or multiple payments and invoices; track partial allocation and remaining amount; do not infer paid status without evidence |
| UC03 Settlement | Payment-level sales, fees, refunds, payout batches, bank deposits | Reconcile gross-to-net with explicit fee/refund/adjustment lines; identify variance |
| UC04 Procurement | PO lines, goods receipt lines, supplier invoice lines | Check quantities, units, unit prices and net amounts with explicit tolerances; flag unmatched/missing line data |
| UC05 Expense | Receipts, expense records, card/bank statements | Extract and review receipt fields, link expense and payment, detect possible duplicates and missing evidence |
| UC06 Complex allocations | Multiple records on either side, including split/batched payments | Produce constrained match groups, partial allocations, residuals, alternatives and review queue |
| UC07 Recurring close | Prior approved decisions and new-period data | Suggest and validate rules; reuse templates; carry open items; compare runs |
| UC08 Audit/review | Source files, run results, decision history | Inspect source rows/pages, rule versions, edits and allocations; export reproducible reports |

## 5. Financial domain specification

### 5.1 Entities and relationships

- Project: unique ID, display name, isolated data, default locale/currency, settings, reporting periods.
- Source document: original bytes or lossless preserved copy, fingerprint, source type, import batch, parser version, import status; origin row/sheet/page and extraction location where available.
- Source record: original values, source locator and stable identity. Normalized record: source link, entity/account, record type, transaction and posting dates, identifiers, signed amount and currency, description, counterparty, direction, metadata, validation flags.
- Document line: invoice/PO/receipt identifier, line identifier, item, quantity, unit of measure, unit price, tax/discount and net amount as available. Do not claim quantity reconciliation when essential fields are absent.
- Workflow: data roles, field mappings, transformations, match rules, thresholds, constraints, period/cutoff policy; versioned.
- Candidate: one or more records, proposed allocation edges, evidence, rule version, score, alternatives and ambiguity flags.
- Match group and allocations: record references, exact allocated amounts, currency, explicit fee/adjustment/FX evidence and remaining residuals; decision state and provenance.
- Exception: reason/category, affected records, severity, status, notes and resolution history.
- Run: input versions/fingerprints, configuration and engine version, deterministic results, timestamps, limits and status; completed snapshots retained.
- Rule suggestion: supporting historical cases, counterexamples, scope, proposed condition, validation results and approval state.
- Audit event: event ID, actor label/local context, timestamp, entity, action, before/after references and reason.

### 5.2 Non-negotiable invariants

- INV01: Authoritative money uses exact decimal or integer minor units with explicit currency and rounding policy; no binary float accounting totals. Invalid precision, overflow and rounding residuals must be reported.
- INV02: For each record, signed original amount equals signed allocated amount plus signed residual under the defined direction convention. No over-allocation or reuse of already allocated value. Cancellations/reversals are explicitly represented, not erased.
- INV03: For each match group, normalized sides balance after explicit fees, credits, documented FX and adjustments; unexplained variance remains visible. Tolerance is not permission to fabricate balancing entries.
- INV04: Never net amounts across unrelated entities, accounts or currencies without explicit workflow scope. FX conversion requires supplied rate/evidence, date, policy and visible rounding differences; otherwise flag unsupported comparison.
- INV05: Original source bytes and values are not overwritten by normalization, manual corrections, rule changes or reruns. Corrections create derived versions. Source deletion is explicit and cannot leave silently broken audit references.
- INV06: Confirmed results retain allocations and rule/input versions. Unconfirm/reopen requires reason and new history. Closed runs are not mutated by simulation or a newer rule.
- INV07: Ambiguity, incomplete extraction, solver limits or material conflicts prohibit automatic confirmation. Manual decisions must satisfy allocation integrity and record reason where overriding soft criteria.
- INV08: Project isolation, transactional commits and reproducible outputs for the same input/configuration/engine versions; nondeterministic metadata such as run ID/time excluded from canonical result comparison.
- INV09: Bank opening plus net movements equals closing where those data are provided and mapped; report missing balances as unavailable, never pretend the period closes.
- INV10: Do not classify unmatched records as fraud, or local review as external approval/certification. No automatic payment or ledger posting.

### 5.3 States

Import: pending → parsing → needs mapping/review or rejected → validated → committed; cancellation/failure leaves previous committed state intact.
Match: proposed → confirmed/rejected/ambiguous; confirmed → reopened by explicit action; partially allocated records retain outstanding residuals. Record rollups derive from allocations, not independent editable flags. Duplicate-suspected is a flag, not permission to delete.
Run: draft → running → completed/failed/cancelled/limited; review → finalized snapshot. A finalized report can retain open exceptions if clearly disclosed; must not label unresolved amounts fully reconciled. A subsequent run may carry eligible residuals but must not double allocate previous confirmed amounts.

### 5.4 Direction, precision and default policy (normative)

- Preserve original signed amount and debit/credit columns. Mapping must explicitly specify source perspective and whether a source debit means increase or decrease; never infer a universal meaning from the label alone. For bank asset movement from the account owner's perspective, money entering the account is positive and leaving is negative. An asset-ledger debit increases the bank asset; a credit decreases it. A bank statement may use a different perspective. For other accounts require their declared account type and sign mapping.
- Match same-direction bank/ledger movements after normalization. For invoice/payment and settlement workflows, normalize to explicit obligation, settlement, deduction, or reversal roles; compare allocated magnitudes within the compatible role/direction and currency. Do not compare raw signs across different account types. Invoice increases outstanding obligation; payment and credit reduce it; reversal restores the amount it actually reverses. Preserve direction in all source and audit views. For every signed record, allocated + residual = original; both allocations and residual respect original direction, unless zero. Group equations use explicit role coefficients: gross - fees - refunds +/- documented adjustments = net; invoice obligation - allocated payments - credits = outstanding. No hidden netting.
- Authoritative money: currency-specific minor units for posted amounts, exact decimal intermediate arithmetic; maintain currency code and applicable precision. Reject/quarantine nonrepresentable input rather than silently round. For derived calculations, default round-half-to-even at explicit posting boundary to configured currency precision; record pre-round value, rounding difference, method and policy version. A documented source policy may override (e.g. half-up); no implicit rounding at each intermediate step. FX requires supplied rate, quotation direction, date and policy, with both currency legs preserved. Never infer a rate from the desired match.
- Defaults: amount tolerance = 0 minor units, date window = 0 calendar days, quantity tolerance = 0, unit-price tolerance = 0, FX disabled. Date comparison uses declared transaction/posting date role and project timezone; date-only values are not converted through UTC. User-configured nonzero tolerances may generate proposals but do not erase differences or create adjustment entries. Hard scope/entity/account/currency restrictions always apply.
- Required default solver budgets: max 8 records per side / 16 total per automatic grouped search; max 64 eligible neighbors per record per search block; max 100,000 explored states per connected ambiguous component; 250 ms soft wall-time guard per component, 120 s ordinary-run target, 2 GiB process-tree memory target. Larger groups remain available for manual review with integrity checks. Candidate truncation or resource/time exhaustion marks the affected component LIMITED; it never proves uniqueness. Deterministic count budgets govern reproducible search; wall-time/memory cancellation is recorded as an incomplete run, not a reproducible completed result. User-configured budget overrides are explicit and versioned; product defaults require owner approval to change; no silent dropping of records.

### 5.5 Auto-confirm policy (normative)

Default mode: automatically propose candidates, confirm only eligible strict exact matches. User can disable all automatic confirmation. An automatic confirmation is permissible **only if every condition holds**:

1. Workflow and mapping are approved, current, scoped, and their input records valid; no unresolved extraction, sign, currency, precision, duplicate or identity issue affecting the component.
2. Candidate uses a published auto-confirm-eligible rule. Initial eligible rule: one-to-one exact trusted unique transaction/reference identifier + exact monetary amount + compatible normalized direction/role + equal configured date + matching scope/currency. Trust and identifier namespace must be explicitly configured; a shared generic memo is not a trusted identifier. Unique amount/date without reference is a proposal only.
3. All hard invariants hold, allocations conserve amounts, and there is zero unexplained monetary/quantity discrepancy. No undocumented fee, FX, rounding, reversal or other adjustment. No soft-tolerance override.
4. No competing feasible allocation or duplicate exists across the eligible component; candidate enumeration is complete for the rule's declared domain. No candidate cap, timeout, unresolved overlap, rule conflict or stale input. Evaluate conflicts before committing; do not greedily consume records to manufacture uniqueness.
5. Automatic confirmations are committed transactionally and store policy/rule version, exact evidence, alternatives/uniqueness check and allocations. Otherwise produce a reviewable proposal or explicit exception. Manual confirmation still cannot override hard invariants.

Fuzzy, partial, grouped, three-way, FX, inferred-fee and adaptive matches are **proposal-only by default in full V1**. No expansion of auto-confirm eligibility in V1. A high score alone never permits automatic confirmation. Rule approval for proposal generation is distinct from auto-confirm authorization. Coverage, precision, abstention and review workload must be reported together.

## 6. Functional requirements and acceptance criteria

Each row is a binding capability and its minimum observable acceptance test. IDs are stable for traceability. Tests use independent expected outcomes; positive cases must not pass by returning an empty result, and negative cases must not pass by hiding errors.

### 6.1 Projects, import and mapping

| ID | Priority | Requirement | Acceptance criterion |
|---|---|---|---|
| FR01 | C | Create, open, rename, archive and explicitly delete isolated local projects; period and settings management. | Two projects containing identical identifiers remain isolated; destructive actions prompt; reopening preserves state. |
| FR02 | C | Multi-file CSV/TSV and XLSX import with sheet selection, delimiter, encoding, locale, header and column detection. | Import UTF-8/BOM, supported legacy encoding, quoted multiline cells, multi-sheet workbooks, locale numbers/dates; display invalid rows without dropping silently. |
| FR03 | C | Text PDF extraction and local OCR for scanned PDFs and common PNG/JPEG images; page selection and review. | Fixtures include text tables, scanned invoices, rotated/low-quality pages; user can inspect source, correct derived fields and flag unreadable fields. Unsupported layout/language, encryption or extraction failure has explicit error. |
| FR04 | C | Preview, schema inference, user-confirmed field mapping, field types, transform preview, reusable import presets. | Ambiguous dates and amount signs require confirmation; unmapped required fields block affected records, optional missing fields are visible. |
| FR05 | C | Canonical financial records and import validation including line-level procurement fields, credits, refunds, fees, multiple currencies, custom metadata. | Independently expected values match source fixtures; invalid precision, currency, dates and quantities are quarantined with reasons. |
| FR06 | C | Source provenance, import fingerprints, overlap/duplicate detection and safe reimport. | Reimport same file warns and prevents accidental duplicate ingestion; distinct legitimate equal transactions remain distinguishable; original source still opens. |
| FR07 | C | Transaction explorer with search, filters, sorting, pagination/virtualization, source inspection and versioned corrections. | 100k-row fixture can be browsed; correcting a value preserves original and marks affected run stale; no fabricated data in real projects. |

### 6.2 Reconciliation engine and decisions

| ID | Priority | Requirement | Acceptance criterion |
|---|---|---|---|
| FR08 | C | Configurable exact reference, amount/date and normalized text matching. | Unique exact fixture resolves; duplicated identical keys are ambiguous rather than confirmed arbitrarily. |
| FR09 | C | Fuzzy and weighted evidence matching with date/amount windows, normalized identifiers and counterparty evidence. | Noisy fixture produces correct candidate; score breakdown is inspectable; score is not described as probability unless independently calibrated. |
| FR10 | C | One-to-one, one-to-many, many-to-one and many-to-many allocations, including partial payments. | Ground truth covers each cardinality, competing groups, partial residuals and equal-sum distractors; no over-allocation, duplicates or unreported limits. |
| FR11 | C | Fee-adjusted settlement, refunds, reversals, credit notes and documented FX handling. | Gross-to-net fixture with fees and refunds balances; missing fee evidence/FX rate yields review; opposite-sign reversals are traceable. |
| FR12 | C | Three-way line-level reconciliation for purchase orders, goods receipts and invoices. | Partial receipt, price variance, duplicate invoices, mixed units and missing line IDs are handled; quantity mismatch cannot be masked by total equality. |
| FR13 | C | Candidate indexing, constrained grouping and bounded solver with cancellation, deterministic tie handling and alternatives. | Dense ambiguous fixture finishes or returns explicit limited state under declared resource budget; proven feasible groups distinguishable from uncertain ones; no claim of global optimality without proof. |
| FR14 | C | Match explanation including input records, individual evidence, rule/threshold, allocated amounts, residuals and ambiguity. | Reviewer traces every confirmed or proposed group to source rows/pages and sees why conflicting candidate is not automatically accepted. |
| FR15 | C | Manual link, split, allocate, confirm, reject, unconfirm and reopen with validation and audit. | Reject overlapping allocation; accept legitimate partial allocation; reason preserved for reopen/override; hard invariants cannot be bypassed. |
| FR16 | C | Period-aware runs with preview, unmatched carry-forward, progress, cancellation and reproducible results. | Prior confirmed allocations are not reused; identical snapshots produce canonical equal results; failed/cancelled rerun leaves earlier snapshot intact. |

### 6.3 Rules and exceptions

| ID | Priority | Requirement | Acceptance criterion |
|---|---|---|---|
| FR17 | C | No-code workflow builder: data roles, field transforms, ordered rules, conditions, weights, scopes and tolerances. | User builds reference and fee rules, sees conflicts and validates types; malformed rule rejected; no arbitrary code execution. |
| FR18 | C | Versioned rules, dry-run and explicit publish/revert. | Rule edit creates new version; dry-run changes no approved data; revert restores prior config without erasing audit history. |
| FR19 | C | Exception categorization: duplicates, missing/unmatched, over/underpayments, fees, amounts, dates, conflicts, extraction problems and solver limits. | Each category has a positive/negative fixture; exceptions link to evidence and show materiality/residual without double counting. |
| FR20 | C | Review queue, notes, filters, resolve/reopen and local approval actions. | User records reason/evidence and resolves or leaves open; all actions auditable; no automatic fraud label. |

### 6.4 Flagship features (V1)

#### F1 — Adaptive Reconciliation Engine (primary flagship)

The engine derives **suggestions**, not autonomous changes, from user-confirmed history using CPU-only statistical pattern discovery or constrained rule induction. Examples: recurring identifier normalization, stable date offsets, percentage/fixed fees and counterparty-specific mappings. This is not general AI, a trained LLM, or an automatic accounting decision maker.

| ID | Priority | Requirement | Acceptance criterion |
|---|---|---|---|
| FR21 | F | Discover scoped patterns from approved match history; show evidence count, counterexamples, provenance and proposed rule. | Synthetic recurring fee pattern yields a usable rule; inconsistent history or insufficient evidence yields no unsupported suggestion; rejected matches are not positive labels. |
| FR22 | F | Validate suggestions on historical holdout data and negative cases; human approval before activation; allow rejection and disable/revert. | Rule trained on earlier periods is tested on untouched later periods; UI displays sample size, coverage, conflicts and errors; no rule activates without approval. |
| FR23 | F | Monitor rule usage, overrides and evidence drift; preserve rule lineage and approved results. | Contradictory new data generates review signal; disabled rule stops future application; previously approved runs remain unchanged. |

Required guardrail: at least five distinct approved examples across two periods before generalizing a recurring rule, unless user explicitly authors a manual rule. This is an initial product threshold, not a claim of statistical sufficiency. Validation must report insufficient holdout evidence and keep unvalidated suggestions from automatic confirmation.

#### F2 — Visual Reconciliation Graph

| ID | Priority | Requirement | Acceptance criterion |
|---|---|---|---|
| FR24 | F | Interactive graph of source records, match groups, allocations, fees/refunds and residuals, with zoom/filter and source drilldown. | Complex payout fixture graph totals exactly agree with table/report; edge amounts and directions visible; selected item opens corresponding record. |
| FR25 | F | Show proposed, confirmed, ambiguous and unresolved relationships; manageable subgraph rendering for large datasets and table fallback. | User focuses on selected group without rendering every 100k transaction node; keyboard-accessible table exposes equivalent information. |

#### F3 — Historical Replay & Rule Simulator

| ID | Priority | Requirement | Acceptance criterion |
|---|---|---|---|
| FR26 | F | Replay frozen input snapshots with a selected new rule/config version in isolation. | Before and after checksums of approved source/allocations unchanged; same simulation inputs reproduce canonical results. |
| FR27 | F | Compare baseline vs candidate match coverage, changed allocations, residual amounts, conflicts, new ambiguities and errors where labeled data exists. | Independent fixture identifies all changed groups; coverage not labeled precision; explicit review required to publish rule and rerun live work. |

#### F4 — Portable Reconciliation Templates

| ID | Priority | Requirement | Acceptance criterion |
|---|---|---|---|
| FR28 | F | Import/export versioned template containing schema mapping, transforms, rules, tolerances, workflow and report settings. | Export/import roundtrip equivalent config on clean project; preview/validate before activation; unsupported version rejected or migrated visibly. |
| FR29 | F | Prevent accidental disclosure of raw data, history, secrets, absolute local paths and learned identifiers; review remaining user-defined literals. | Template contains no source rows or hidden sensitive metadata; preview warns about counterparty/account literals; malformed template cannot execute code. |
| FR30 | F | Provide reusable starter configurations for common bank CSV, invoice/payment, payout, expense and PO workflows. | Each starter runs against documented synthetic fixture; no claim of official provider integration or universal bank support. |

### 6.5 Audit, reports and persistence

| ID | Priority | Requirement | Acceptance criterion |
|---|---|---|---|
| FR31 | R | Append-oriented decision history, source lineage, rule/run versions and manual action evidence. | Reviewer reconstructs historical decision without latest rule; audit events survive restart; local logs not marketed as tamper-proof against device owner. |
| FR32 | R | Reconciliation dashboard and reports for totals, matches, unmatched, exceptions, allocations, residuals, audit and balance/quantity where applicable. | All summary amounts reconcile to detailed records by currency; counts define unit and denominator; unresolved items visibly labeled. |
| FR33 | R | Export CSV, XLSX and printable PDF; filter/export scope and report metadata. | Exports open independently and reconcile to app results; source/run/version/filters included; spreadsheet formula injection mitigated; PDF is readable across pages. |
| FR34 | R | Transactional persistence, crash recovery, schema migrations, backup and restore including source files. | Interrupt import/run/commit and recover consistent state; restore on fresh profile with verified source hashes; migration failure preserves recoverable backup. |
| FR35 | R | Stable documented extension interfaces for parsers, adapters, strategies, rules and reports. | Add a sample adapter/strategy via documented internal interface and test; no mandatory arbitrary native plugin loading or external SDK promise. |

### 6.6 Commercial readiness

| ID | Priority | Requirement | Acceptance criterion |
|---|---|---|---|
| FR36 | R | Standalone Windows installer and Linux packages; versioned release artifacts and install/uninstall guidance. | Install, launch, run demo, persist and export on actual target OS; uninstall behavior documented and user data not silently removed. |
| FR37 | R | Signed offline perpetual license verification, issuer-side key generation/signing tool, license status screen and documented recovery. | Valid license enables product offline; tampered signature/wrong product invalid; private key absent from app/source artifacts; invalid license never destroys or locks existing data export. |
| FR38 | R | Onboarding, supported-format matrix, synthetic sample projects, user guide, troubleshooting and limitations. | Clean install user can complete core workflows without developer assistance using included guide/demo. |
| FR39 | R | Dependency inventory, license notices, reproducible build procedure, version/changelog and release checksums. | Commercial redistribution reviewed; exact versions locked; artifacts tied to commit; unsupported/unreviewed dependency issues disclosed and blocking when material. |

### 6.7 Opening items, updates and commercial operations

| ID | Priority | Requirement | Acceptance criterion |
|---|---|---|---|
| FR40 | C | Import opening outstanding items from a prior spreadsheet/system as a dedicated source batch, with as-of date, account, role, original identifier, known original amount, outstanding residual and currency. | Import pre-existing invoice 100 with 40 outstanding; a subsequent payment of 40 closes only the residual. Missing original amount is explicitly unknown, not fabricated. Duplicate carry-forward and opening batch overlap are flagged. Reimport cannot duplicate opening exposure. Opening balances and outstanding item lists are distinct and not added twice to bank movement totals. Audit links opening values to imported evidence, not invented historical matches. |
| FR41 | R | Manual offline-compatible update process with signed release manifest, artifact verification, version compatibility and backup before migration. | Verify manifest and artifact signature/digest using trusted release key; reject corrupted or wrong-version artifact; preserve data after failed migration and document recovery/restore. No mandatory update server, automatic external traffic or unsigned executable installation by app. |
| FR42 | R | Commercial delivery readiness: owner-approved EULA/terms, support instructions, compatibility/language matrix, privacy disclosure, versioned known limitations and diagnostic export. | Release checklist records approved terms and real support contact supplied by owner; diagnostic bundle preview excludes raw records and paths by default; clean install user locates help, terms, update and recovery instructions. No fabricated contact or legal approval. |

## 7. User experience and information architecture

Professional desktop data workspace, not generic marketing dashboard. Primary interaction is a split-pane reconciliation workspace. Dashboard is a summary and navigation surface, not the entire product. Use consistent typography, density, spacing, color semantics, component states and keyboard interactions; no decorative nonfunctional controls.

| Screen | Required content/actions |
|---|---|
| Project launcher | Recent/create/open/archive projects, demo separation, backup/restore entry |
| Overview/dashboard | Source status, period, per-currency summaries, confirmed/proposed/open counts, residuals, workflow actions |
| Import & mapping | File queue, preview, source/sheet/page picker, inferred fields, correction/validation, presets |
| Transaction explorer | Search, typed filters, column settings, source drilldown, row details, derived corrections |
| Reconciliation workspace | Source panes, candidate/group list, detail and allocation editor, remaining amounts, confirm/reject/reopen, run controls |
| Match inspection/graph | Evidence breakdown, alternatives, allocation relationships, source drilldown, graph/table toggle |
| Exceptions | Filters, severity/category, affected records, notes, resolve/reopen, outstanding amount |
| Workflow builder | Ordered steps/rules, type validation, scope/tolerance, preview, versions |
| Adaptive suggestions | Pattern, examples/counterexamples, holdout results, approve/reject/disable |
| Historical replay | Baseline/candidate version picker, run comparison, conflict drilldown, publish action separate |
| Template manager | Import/export, preview data-free configuration, literal warning, version checks |
| Audit history | Time/version/action filters, source/run links, previous decision inspection |
| Reports | Preview, period/currency/filter scope, CSV/XLSX/PDF export |
| Settings/license | Locale/currency, resource limits, theme, local paths, backup settings, license status and import |

### 7.1 Primary user journey

Create project → select workflow or template → import sources → confirm mappings and resolve parsing issues → run matching → inspect proposed/ambiguous groups → review exceptions and residuals → confirm/finalize snapshot → export → optionally save template or review adaptive suggestions. Next period can reuse settings and carry eligible outstanding items.

### 7.2 Interaction requirements

- Light and dark themes; readable typography, non-color-only status encoding, visible focus, meaningful labels and tab order. Key workflows usable without mouse; graph has table equivalent.
- Data tables prioritize density and readability, sortable columns, filtering, search, virtualized/paged rows and persistent selection. Numbers right-aligned, currency explicit, negative/zero values clear.
- Long operations show progress or honest indeterminate state, cancellation and error recovery. Never freeze entire UI for parsing/matching.
- Empty, loading, error, partial/limited, offline and successful states must be implemented. Fake charts, hardcoded metrics and dead controls are unacceptable. Demo data is explicitly labeled and isolated.
- Confirm destructive actions; allow reversals via domain-safe mechanisms, not history deletion. At minimum support typical 1280×720 desktop layouts; no critical controls unreachable at that size.
- Mandatory visual design: cohesive React design system with persistent left navigation, compact top action/period bar, aligned data grids and split-pane record/candidate inspector. Use restrained neutral surfaces, semantic status colors, consistent 4/8 px spacing, readable typography and clear active/focus/disabled states. Avoid generic SaaS cards, oversized headings, excessive rounding, gradients, unstyled native widgets and decorative filler. Use Linear for hierarchy, Stripe for financial clarity and DBeaver for workspace organization as visual quality references, not copies.
- Commercial UI acceptance: inspect actual rendered dashboard, import/mapping, reconciliation, exceptions and graph at 1280×720 and 1920×1080 in light and dark themes. No clipping, overlap, inaccessible actions, inconsistent spacing or unfinished controls. The owner must accept the visual quality before release; passing backend tests cannot substitute for this gate.

## 8. Non-functional requirements

Numerical targets below are mandatory acceptance baselines, not measured performance or customer promises. Reference environment: 4 logical CPU cores, 8 GiB RAM, SSD, no GPU, release build; record exact OS/hardware. Where a threshold fails, report evidence, optimize, or document a product-owner-approved revision; do not silently lower it.

| ID | Requirement | Verification / baseline |
|---|---|---|
| NFR01 | Offline/local-first | On clean install with network disabled, import, OCR with bundled offline resources, match, review, license verification, simulation and export work. No telemetry by default; no financial data egress. |
| NFR02 | Monetary/data integrity | Zero invariant violations or incorrect automatic confirmations on required golden safety cases; property tests across signs, partials, currencies and rounding. |
| NFR03 | Matching quality | On independently labeled clean exact-match fixture, 100% correct automatic groups. On declared noisy fixture, target ≥99.5% auto-confirm precision and ≥95% correct group proposal recall; separate ambiguous/limited cases. Report raw counts; do not infer production accuracy. |
| NFR04 | Import scalability | 100k structured records imported and validated in ≤60 s target, excluding OCR; benchmark 1k/10k/100k records. |
| NFR05 | Solver scalability | 100k total structured records with indexed, bounded candidate density target ≤120 s for ordinary matching; difficult combinatorial fixture gets explicit limit and review rather than indefinite search. Report candidate density, cardinality and limits. |
| NFR06 | Memory and responsiveness | Target peak process-tree RSS ≤2 GiB for representative structured 100k workload; typical visible table/filter response ≤250 ms after loaded/indexed; long operations off UI thread. |
| NFR07 | Cancellation | Cancellation acknowledged in UI ≤1 s target; safe stop/checkpoint within 5 s target for controlled tasks; external OCR may require bounded child termination. No partial commit corruption. |
| NFR08 | Reliability | Forced termination tests for import, match commit, simulation and backup; previous completed snapshot survives. No known reproducible data-loss defect at release. |
| NFR09 | Security | Untrusted inputs parsed with explicit file/page/row/decompression/CPU budgets, safe paths and no remote content execution. Tauri IPC least privilege, no arbitrary shell access from UI, no secrets in builds/logs. |
| NFR10 | Privacy | Local project isolation, minimal diagnostics, opt-in sanitized diagnostic export; document OS filesystem permissions and backup handling. Do not promise encryption at rest or secure deletion unless implemented and tested. |
| NFR11 | Reproducibility | Same source/config/engine versions produce same canonical results under stable ordering; versioned schema and deterministic fixtures. |
| NFR12 | Accessibility | Keyboard navigation and focus, readable contrast (WCAG AA contrast target for applicable UI), non-color-only statuses, text alternatives for graph. Test key journeys. |
| NFR13 | Installability | Actual Windows and Linux release builds verified on supported environments; list versions and prerequisites. macOS only when actually built/tested. |
| NFR14 | Maintainability | Typed modules, tests, dependency locks, documented build, CI, reviewed third-party licenses; no critical known security issue left undisclosed. |

Safety acceptance applies independently of aggregate precision: any failed safety golden case blocks release. For noisy precision evaluation, require at least 200 eligible auto-confirmed groups to evaluate the point-estimate target, disclose numerator/denominator and a 95% binomial confidence interval; report insufficient sample as NOT EVALUATED, not pass. This sample floor is not proof of 99.5% real-world accuracy. Report exact-rule coverage against eligible groups separately; abstaining on every record is not acceptance. Evaluate proposal recall by supported cardinality/rule family rather than masking a failing family with abundant easy cases.

Metrics: auto-confirm precision = correct auto-confirmed groups / all auto-confirmed groups; group proposal recall = ground-truth groups represented with correct members and allocations / all eligible labeled groups. Also report allocation-level error, residual accuracy, coverage (with denominator), ambiguity rate and resource limits. Empty auto-confirm denominator is N/A and not a pass. Publish fixture size and expected outcomes; do not tune using holdout labels. Synthetic metrics do not establish real-world accuracy or elapsed-time savings. Required usability criterion: complete documented core demo end-to-end without CLI or developer intervention; measure time against a documented manual baseline when possible, not as a fabricated result.

## 9. Edge cases and failure behavior

| Situation | Required behavior |
|---|---|
| Same amount/date with multiple plausible references | Display alternatives, do not auto-confirm on tie |
| Split payments, batched settlements, partial receipt | Allocate exact portions, preserve residuals and scope |
| Fee missing or unexplained rounding | Show discrepancy; no hidden balancing line |
| Different currencies, missing exchange rate | Block comparison or require explicit supported conversion |
| Missing invoice/PO identifiers or line fields | Flag insufficient evidence; manual review; no false three-way match |
| Duplicate file vs legitimately duplicated transaction | Distinguish fingerprints from economic identity; review overlap |
| Refunds, chargebacks, reversals, negative values | Explicit links/signs; retain original and reversal |
| Ambiguous dates, malformed numbers, locale separators | Review/validation before authoritative values |
| Corrupt/encrypted PDF, OCR unreadable, huge file | Actionable error or quarantine; enforce resource limits |
| XLSX formulas/external links/macros | Do not execute; use documented cached-value policy or require values; warn unsupported content |
| Period boundary, late settlement | Configurable date scope and carry-forward; no double allocation |
| Rule drift or conflicting manual history | Suggest review, no silent adaptive update |
| Cancelled run, disk full, unexpected shutdown | Roll back or recover; previous results stay available |
| Old template/database format | Validate/migrate with backup or reject safely |
| Local file tampering / invalid license | Safe failure, no data destruction; documented recovery |

## 10. Mandatory architecture and business constraints

| Layer | Required implementation |
|---|---|
| Financial core and application services | Rust (native, typed, independent of presentation) |
| Desktop runtime and IPC | Tauri v2, Rust commands |
| User interface | React + TypeScript, bundled local web assets |
| Persistence and analytical queries | SQLite; single authoritative transactional store |
| Monetary representation | Rust exact decimal/integer minor units; lossless decimal strings or integer strings over IPC |
| OCR | Offline Tesseract with bundled English data; redistributable local PDF extraction/rasterization dependencies |
| Distribution | Standalone Windows x64 installer (MSI or EXE); Linux x64 AppImage or verified native package |
| Development | Existing Arch Linux workspace; reproducible locked Cargo and frontend dependencies |

**No architecture substitution.** Python, GTK application UI, Qt, Electron, cloud services, separate backend processes or alternative frontend/database stacks are not permitted in the shipped application. Tauri's required operating-system WebView and Linux GTK/WebKitGTK system libraries are not alternative UI architectures. Bundled native OCR/document-processing tools are permitted only for their stated function. Existing Python code may be used solely as a development reference or independent test oracle, not as a product runtime. Preserve verified business logic and golden cases when porting; existing Python execution is not evidence that the Rust implementation passes.

Rust owns financial arithmetic, allocations, rules, validation, audit and persistence. React renders and submits typed actions; JavaScript floating-point values must not determine authoritative monetary results. IPC is least-privilege and local. No network service, listening server, mandatory LLM, GPU, telemetry or customer-data egress. No separate database engine or duplicate authoritative state.

The commercial requirements govern technical decisions: Windows installation and offline execution, professional UI, data integrity, redistributable dependencies, maintainability and resource efficiency. Local development convenience, failed downloads, compilation friction or agent preference cannot override them. Resolve problems within the locked stack; a genuine external blocker is reported, never an authorization to substitute architecture. Ordinary implementation choices (solver algorithms and compatible libraries within this stack) are permitted only within all requirements; no alternative-stack prototypes, exploratory product builds or repeated research loops.

A working integrated Rust/Tauri/React vertical slice and target-platform packaging must be established early, not deferred until all features are built. Windows release requires actual Windows clean-install evidence; Linux results never establish Windows compatibility. Missing target runner, owner credentials or legal approvals must be reported accurately, without substituting a different architecture or claiming release readiness.

## 11. Commercial delivery

- Sell compiled standalone Arithfold under a perpetual offline license. Pricing, payment/download channel, refunds and paid major upgrades are owner-controlled; no website, activation server or payment integration required in V1. Source-code sale is excluded.
- Signed license payload identifies product, edition, version scope and license ID. Issuer private key stays outside application and distributed source; embedded public key verifies offline. Document recovery/reissue; invalid license never destroys data or blocks existing-data export. No mandatory device fingerprinting, offline revocation or piracy-prevention claims.
- Windows is primary; Linux secondary. Deliver installers, checksums, dependency licenses/notices, version notes, onboarding, synthetic examples, compatibility matrix, known limitations and support/recovery instructions. All required product dependencies must support offline installation or be included as offline prerequisites. No external publishing or spending without owner authorization.
- Primary customers: independent bookkeepers and small finance teams reconciling spreadsheet exports. English UI/docs; support IDR and configured currencies and tested Indonesian/English locale formats. English OCR required; other OCR languages and macOS are not V1 obligations. No tax or compliance certification claims.
- Actual sale requires owner-approved EULA, privacy/refund/support terms, payment channel, production signing keys and genuine support contact. Draft legal terms are not legal approval. Document signing/OS warnings truthfully. Support uses version, OS, reproducible steps and optional sanitized diagnostics; no routine request for financial source files. Updates use signed manifests and safe migration (FR41). Missing owner inputs block sale, not implementation.

## 12. Verification and traceability

### 12.1 Required independent test suites

| Suite | Coverage | Evidence |
|---|---|---|
| T01 Import/domain | FR01–07, INV01/04/05/09 | Real supported file formats generated from known ground truth, invalid/duplicate/locale cases, OCR source inspection |
| T02 Matching | FR08–16, INV01–08 | Exact/fuzzy/group/partial/fee/refund/FX/three-way, adversarial ties, independent expected allocations |
| T03 Rules/exceptions | FR17–20, INV02/05–10 | Validation, rule conflicts, review, reopen, no hidden adjustment |
| T04 Adaptive | FR21–23 | Chronological train/holdout separation, negative examples, approval/version rollback |
| T05 Graph/replay/templates | FR24–30 | Graph/table agreement, snapshot isolation, template roundtrip and privacy |
| T06 Audit/report/storage | FR31–35, FR40 | Export reconciliation, backup/restore, interrupted writes, migrations, source preservation |
| T07 UX | All user journeys and section 7 | Automated interaction tests plus rendered screenshot/manual usability check; no dead controls |
| T08 Security/release | FR36–39, FR41–42, NFR01/09/10/13/14 | Malformed inputs, injection, IPC, license tamper tests, actual OS clean install, dependency review |
| T09 Performance | NFR03–07/11 | Reproducible workload generator, 1k/10k/100k, dense ambiguous fixture, timing/RSS, limits and quality metrics |

Use deterministic unit, integration, end-to-end, property-based, parser robustness, migration, recovery and packaging tests. Golden labels must be specified independently of the algorithm under test. For complex groups test exact membership and allocation amounts, not just aggregate totals. Distinguish synthetic tests, third-party sample compatibility and production claims. Store evidence in a compact machine-readable or Markdown release report containing requirement ID, test ID, actual command/result, artifact location, environment and status (PASS/FAIL/NOT RUN/BLOCKED).

### 12.1a Independent test oracle and change control

Appendix A is the fixed specification oracle, authored outside the implementation agent and not accountant-reviewed. Preserve all expected outcomes, cases and assertions; changes require explicit owner approval. Verify against an owner-controlled copy/hash when supplied. A public golden set is not a blind holdout. Private labeled data must remain inaccessible during tuning and be evaluated independently after candidate freeze. Missing independent evidence is BLOCKED/NOT RUN, not PASS or professional validation.

### 12.2 Required end-to-end acceptance scenarios

1. Bank CSV + ledger XLSX: unique match, duplicate ambiguity, unmatched item, exact residual, export, restore.
2. AR payment: multiple invoices settled by one transfer, partial payment and reversal, competing same-sum candidate remains reviewable.
3. Payout: gross, fees, refunds and bank settlement with a deliberate discrepancy; graph and report agree.
4. Procurement: PO 100 units, receipt 90 units, invoice 100 units; flag 10-unit variance; no automatic approval.
5. Expense: scanned receipt with unreadable field and possible duplicate; review derived value and retain original source.
6. Adaptive: repeat a known fee pattern across periods, detect suggestion, replay with held-out data, approve, apply to future run, revert; original run unchanged.
7. Template: export configuration from project A, verify no source data or identifiers leaked, import into project B and execute correctly.
8. Recovery and release: interrupt run, restart, restore backup, verify signed test license offline, install/run/export on Windows and Linux.

### 12.3 Release gates

- G1 Domain integrity: all invariants and required negative tests pass; no known data loss or silent over-allocation.
- G2 Functional completeness: all C requirements (including FR40) verified, supported input limitations documented.
- G3 Differentiation: all F requirements verified end-to-end; no placeholder adaptive/graph/replay/template UI.
- G4 Product usability: all required screens and flows operational; visual acceptance in §7.2, accessibility checks, no critical interaction defects and owner approval of the rendered UI.
- G5 Reliability/security: backup/recovery, parser protections, license and dependency review complete; no unresolved material release blocker.
- G6 Performance: baseline tests executed with actual evidence and limits; deviations documented and owner approval required for material changes.
- G7 Distribution: locked architecture in §10 verified in shipped artifacts; all R requirements (including FR41–42), release artifacts and actual Windows/Linux install tests. A Linux compile alone is not Windows verification; macOS not required unless advertised.

A release candidate is not commercially verified until mandatory gates pass. If an OS runner/signing prerequisite is unavailable, mark that capability blocked/not tested; do not claim release readiness. Product owner decides acceptance of explicit changes; engineering agent must not silently remove features or downgrade standards.

## 13. Delivery milestones (vertical slices, not scope reductions)

| Milestone | Customer-visible usable scope | Exit gates |
|---|---|---|
| M1 — Locked-stack bank reconciliation | CSV/TSV/XLSX bank + ledger, mapping, opening items, strict exact matching, review/exception queue, audit, dashboard, export, backup, offline license and Windows packaging. Minimal workflow configuration, no OCR/advanced feature claims. | Integrated Rust/Tauri/React UI, early packaging validation; end-to-end bank journey; relevant FR01–02/04–08/14–16/19–20/31–42 (FR35 interfaces relevant to slice; FR40 included), INV01–10 where applicable, applicable security/UX/performance tests and Windows clean install. |
| M2 — Complex matching | Fuzzy proposals, partial and grouped allocations, refunds/fees, payout and AR workflows, no-code rules, documented FX handling, graph and replay. | FR09–11/13/17–18/24–27 and relevant domain fixtures, M1 regression; exact/grouped metrics and solver limits; all applicable gates. |
| M3 — Expanded documents and automation | PDF/OCR, expense, three-way procurement, adaptive suggestions and portable templates. | FR03/12/21–23/28–30, all relevant fixtures, M1–M2 regression and security review. |
| M4 — Full V1 release | All FR01–42, all four flagship features, supported Windows and Linux release artifacts, full product polish and verified performance. | All seven final release gates, no missing mandatory requirement; owner accepts commercial terms. |

Each milestone is an integrated vertical slice of the same mandatory architecture. Missing platform or owner prerequisites are recorded as blockers; they cannot authorize another stack or reduce scope. Complete all milestones; no partial release or publication without owner authorization.

## 14. Definition of done

Full V1 requires all FR01–FR42, INV01–INV10, NFR01–NFR14 and G1–G7 satisfied, including all four flagship features, verified Windows/Linux installation, commercial-quality UI, offline operation, complete source, locked dependencies, build artifacts, reproducible verification evidence and documentation. No prototype, alternative stack, partial milestone or unverified claim is acceptable. Product scope, architecture and acceptance criteria remain locked unless the owner explicitly changes them.

## Appendix A — Initial golden cases (28 specification examples)

All examples use USD exact cents unless stated. B = bank account-owner movement; L = normalized asset ledger movement; I = invoice obligation; P = payment reducing obligation. Dates, account, currency and trusted reference agree unless explicitly varied; distinct records have stable IDs. Auto-confirm enabled for the strict rule in §5.5; all other rules proposal-only. `AC` = automatic confirmation; `R` = review/proposal only (not confirmed); `X` = reject/quarantine or block affected operation. Expected amounts below are authoritative test oracle values, not engine outputs. For manual actions, verify audit and residuals after confirmation. No external accountant has reviewed these cases.

| ID | Input/action | Expected result |
|---|---|---|
| GOLD01 | B +100 ref A, L +100 ref A | AC 100 each; residuals 0 |
| GOLD02 | B -100 ref B, L -100 ref B | AC signed allocation -100 each; residuals 0 |
| GOLD03 | B +100 ref C, ledger asset debit 100 | AC after approved debit mapping; both +100 |
| GOLD04 | B -100 ref D, ledger asset credit 100 | AC after approved credit mapping; both -100 |
| GOLD05 | B +100, L +100, no trusted references | R; confirmed allocation 0 |
| GOLD06 | B +100 ref A, two distinct L +100 ref A | R ambiguous; all confirmed allocations 0 |
| GOLD07 | B +100 ref A, L -100 ref A | R direction conflict; no AC |
| GOLD08 | B +100 ref A, L +99.99 ref A, tolerance 0 | R discrepancy 0.01; no balancing entry |
| GOLD09 | Same as 08, amount tolerance 0.01 | R proposal allowed; discrepancy 0.01 remains; no AC |
| GOLD10 | B +100 ref A on Jan 2, L +100 ref A Jan 1, date window 0 | No AC; unmatched or date exception |
| GOLD11 | Same as 10, date window 1 | R candidate, no AC |
| GOLD12 | USD B +100, EUR L +100, FX absent | X cross-currency comparison; no allocation |
| GOLD13 | EUR obligation 100, USD settlement 110, supplied 1.10 USD/EUR | R explicit FX proposal; manual confirmation consumes EUR100 and USD110 separately; no residual |
| GOLD14 | I 100, P 40 | R; after manual confirm I outstanding 60, P residual 0 |
| GOLD15 | I 100, P 60 + P 40 | R; after manual confirm invoice and both payments residual 0 |
| GOLD16 | I 20 + I 30, P 50 | R; manual allocations 20 and 30; residuals 0 |
| GOLD17 | I 60 + I 40; P1 50 and P2 50; manual edges I1/P1 50, I1/P2 10, I2/P2 40 | All residuals 0; do not assert unique inferred edges from totals alone |
| GOLD18 | I 100 already allocated 80; attempt additional allocation 30 | X; existing allocation 80 and residual 20 unchanged |
| GOLD19 | Sales 1000, fee 25, refund 50, deposit 925 | R; manual confirmation balances 1000-25-50=925 |
| GOLD20 | Same as 19 with deposit 924 | R; discrepancy 1 remains, no artificial adjustment |
| GOLD21 | I 100 paid 100; explicit reversal 100 linked to payment | R; after valid reversal invoice outstanding 100, original payment/history retained |
| GOLD22 | PO 100 units at 10, receipt 90, invoice 100 units at 10 | R; unmatched quantity 10, amount exposure 100; no automatic approval |
| GOLD23 | USD source amount 1.005 with no authorized conversion | X/quarantine excess source precision; no silent rounding |
| GOLD24 | Derived amount 1.005 rounded half-even to 2 decimals; separately 1.015 | 1.00 and 1.02 respectively; signed rounding differences -0.005 and +0.005 retained |
| GOLD25 | Opening bank balance 500; movements +100,-40; closing 560 | Balance difference 0; opening balance not a transaction to match |
| GOLD26 | Imported opening invoice original 100, outstanding 40; P 40 | R; manual confirmation closes outstanding 40 only; no invented historical allocation of 60; reimport not additive |
| GOLD27 | B +100 / L +100 exact ref; unresolved duplicate, truncated candidate set or solver limit in component | R or LIMITED; no AC even if best candidate appears unique |
| GOLD28 | Confirmed snapshot; replay new rule then cancel or reject it | Original snapshot, allocations and source hashes unchanged; no new live decisions |

Appendix cases cover foundational correctness, not exhaustive adversarial coverage. Fixture files and independent executable evaluation must still be produced and verified; expected results above must be preserved. Additional cases should include OCR failures, crash recovery, privacy, adaptive drift, malformed input and full commercial packaging as specified in T01–T09.
