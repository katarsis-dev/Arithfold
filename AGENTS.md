# Engineering Instructions

## Project

- The active user-assigned task takes precedence over the general development roadmap. Do not initiate or resume feature development without explicit user authorization.
- Spec: `docs/prd/Arithfold_PRD_v1.2.md`. Read the sections relevant to the current task.
- Build the full V1: all applicable FR01-FR42 subject to the owner decisions below, M1 through M4, without waiting for approval between milestones.
- Work in milestone order. Start the next one only after the applicable gates of the current one pass.
- If a gate is BLOCKED by an external prerequisite (Windows runner, signing certificate, redistribution review, support contact, independent evaluator), record it, never mark it PASS, and continue all work that does not depend on it, including later milestones. The product is not release-ready while it stays blocked.

## Stack (locked, PRD §10)

- Rust core, Tauri v2, React + TypeScript, SQLite only. No Python or GTK UI in the shipped app.
- The existing Python/GTK code is reference and test oracle only. Do not ship it, extend it or delete it.
- Passing Python tests is not evidence for the Rust implementation.
- First deliver one running Tauri slice (import, exact match, review, export), attach a screenshot, then continue without waiting.

## Owner decisions (override PRD 1.2 where they conflict)

- Zerolab maintains Arithfold under AGPL-3.0-only. FR37 and proprietary purchase or EULA gates are superseded, including those in FR42. Do not gate use on payment, activation, time or device identity. Preserve signed updates, financial controls, privacy, support and release checks.
- M1 includes the minimal part of FR18 needed to version and publish the exact auto-confirm rule.
- M1 tests FR40 with bank/ledger outstanding items; the invoice case moves to M2.
- FR36 requires Windows only at M1, and also Linux at M4.
- Solver: the explored-state count decides LIMITED, so results are reproducible. Wall time is only a generous emergency stop that marks the run incomplete; the 250 ms per-component value is not a result boundary.
- GOLD10: the records stay unmatched with a date exception.
- GOLD27: a duplicate gives R (review); truncation or a solver limit gives LIMITED.
- Reversals add linked reversing allocations; never delete or rewrite the original confirmed allocation.

## Working rules

- Preserve the objective, constraints and acceptance criteria. Implement the requested result, not an unrelated improvement.
- Inspect only relevant files, symbols and tests. Use deterministic tools for search, builds, transformations and verification; avoid dumping large outputs into context.
- For routine work, execute directly. For complex work, choose a design, implement in coherent slices and verify. Investigate alternatives only when uncertainty materially affects correctness.
- Resolve recoverable errors independently: inspect diagnostics, reproduce, identify root cause, consult authoritative docs when necessary, fix and retest. Do not stop at missing dependencies or a failed attempt if a safe path remains.
- Prefer simple, maintainable, correct code; preserve critical invariants. Do not add speculative features, unnecessary abstractions, or dependencies without justification.
- Avoid redundant reasoning, repeated reviews, research loops and unnecessary agents. Documentation and evidence required by the PRD count as requested work; add no other documentation.

## Money safety

- No binary floating point for money.
- Never auto-confirm outside PRD §5.5.
- Never edit golden expected results (PRD Appendix A, `legacy/python/tests/golden/`). If one looks wrong, report it and continue unaffected work.

## Testing

- Run the smallest relevant tests during iteration and broader checks at integration boundaries.
- Report actual failures and unverified behavior. Never fabricate test results or weaken tests to pass.

## Autonomy

- Without asking: read, edit, build, run local tests with synthetic data, add justified dependencies, commit locally.
- Ask first: push, publish, release, delete user data, perform other destructive actions, use production keys, spend money, or change PRD scope, thresholds or financial policy.
- For minor ambiguity, choose the conservative option, log it and continue. Escalate genuine ambiguity, missing authorization or external prerequisites that block progress.
- Preserve credentials, user changes, approvals and security boundaries.
- Use clearly labeled synthetic keys and placeholders for owner-supplied items.

## Progress and completion

- Keep `docs/reports/PROGRESS.md` concise: FR, status, test evidence, decisions, blockers, next step. Resume from it and the current repo state.
- If a session ends early, that is a checkpoint, not completion.
- Finish when all acceptance criteria are met, or only verified external blockers remain. Report changes, verification evidence, remaining limitations and next action concisely.
