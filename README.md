<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="src/assets/symbol-dark.svg">
    <img src="src/assets/symbol-light.svg" alt="Arithfold logo" width="88">
  </picture>
</p>

<h1 align="center">Arithfold</h1>

<p align="center">
  <strong>Local-first financial reconciliation for bank statements, ledgers, invoices, and payout batches.</strong><br>
  Maintained by Zerolab · <a href="https://aritfold.tech">aritfold.tech</a>
</p>

<p align="center">
  <a href="LICENSE"><img alt="License: AGPL-3.0-only" src="https://img.shields.io/badge/license-AGPL--3.0--only-12654e?style=flat-square"></a>
  <img alt="Status: 0.1.0 development build" src="https://img.shields.io/badge/status-0.1.0%20development%20build-84560f?style=flat-square">
  <a href="https://v2.tauri.app/"><img alt="Stack: Rust, Tauri v2, React" src="https://img.shields.io/badge/stack-Rust%20%C2%B7%20Tauri%20v2%20%C2%B7%20React-1a1d21?style=flat-square"></a>
</p>

<p align="center">
  <a href="#overview">Overview</a> ·
  <a href="#design-principles">Design principles</a> ·
  <a href="#current-capabilities">Capabilities</a> ·
  <a href="#getting-started">Getting started</a> ·
  <a href="#development-roadmap-and-limitations">Roadmap</a> ·
  <a href="#architecture-and-verification">Architecture</a> ·
  <a href="#contributing-security-and-licensing">Contributing</a>
</p>

<p align="center">
  <img src="docs/screenshots/screenshot.png" alt="Arithfold desktop app showing the Overview dashboard for a local synthetic receivables project." width="100%">
</p>

<p align="center"><sub>The desktop app running locally on a synthetic project.</sub></p>

## Overview

Arithfold is an offline desktop application for reconciling bank statements, ledgers, invoices, and payout batches. It brings heterogeneous records into one local workspace and helps a reviewer answer three questions: Which records belong together? What is still outstanding? What evidence supports each decision?

It is built for accountants, finance and operations reviewers, and audit teams working with financial records that are sensitive and should remain under local control. Instead of reducing reconciliation to a black-box score, Arithfold keeps each decision inspectable, reversible, and grounded in source evidence.

Core workflows run without a server, account, activation, trial, device binding, or paid feature tier. Project data stays in a local SQLite store, and only eligible, unique, trusted exact bank matches can post without review; competing matches, approximate scores, grouped proposals, and incomplete searches require a person.

## Design principles

- **Local-first.** Reconciliation runs offline against a local SQLite store with no server or account dependency. Projects, backups, and exports remain under the user's operating-system controls.
- **Financial correctness.** Money uses exact integer minor units with explicit rounding at defined boundaries. Automatic posting stays limited to eligible, unique, trusted exact bank matches; missing fees and other discrepancies are surfaced rather than fabricated.
- **Auditability.** Confirmed allocations are not rewritten. Reversals create linked compensating entries, while evidence, rule versions, and history remain inspectable.
- **Reproducibility.** Versioned rules can be previewed and replayed against frozen runs. Bounded searches use explored-state counts to decide when a result is LIMITED, avoiding wall-clock result boundaries.
- **Open source.** The code is licensed under AGPL-3.0-only without proprietary purchase, activation, or EULA gates. Signed updates, privacy, financial controls, and release checks remain part of the design.

## Current capabilities

- **Import and inspect:** map CSV, TSV, and XLSX columns, preview amounts, reuse mappings, quarantine invalid rows, and inspect source evidence. Record opening outstanding items separately from bank statement controls.
- **Match and review:** preview or run versioned rules. Only eligible, unique, trusted exact bank matches can post automatically. Competing matches, approximate scores, grouped proposals, and incomplete searches are not permission to post. Review exceptions, inspect contributions, and trace amounts through a focused graph or table.
- **Reconcile beyond one-to-one:** review partial payments, credits, split allocations, documented currency conversions, and payout sales, fees, refunds, and deposits. A missing fee is a discrepancy, not a fabricated transaction.
- **Test and audit decisions:** compare a candidate rule against a frozen run without changing the ledger. Optional reviewed bank labels support error comparisons. Reverse confirmed allocations with linked compensating entries rather than rewriting the original.
- **Close, export, and recover:** freeze a period snapshot, export CSV, XLSX, or PDF, inspect history, and restore a verified backup as a separate project. A close preserves unresolved balances; it does not certify that the accounts agree.

See [current evidence](docs/reports/PROGRESS.md) and the [user guide](docs/GUIDE.md).

## Getting started

### Requirements

Start with the complete source snapshot, including lockfiles and `docs/licenses/`. Install Git, stable Rust with Cargo, Node.js 22.12+ with npm (the locked Vite also accepts Node 20.19.x), and the [Tauri v2 platform prerequisites](https://v2.tauri.app/start/prerequisites/). The local Tauri CLI is locked in npm; a global CLI is unnecessary.

- **Windows:** MSVC C++ build tools, Windows SDK, and WebView2. Use a native Windows build environment and see the [Windows release checklist](docs/BUILD.md#windows-release-checklist--outstanding) for outstanding build, installation, runtime, and upgrade checks.
- **Linux:** install the distribution's C/C++ toolchain, pkg-config, WebKitGTK 4.1 development libraries, and other Tauri prerequisites. The Linux debug app has been exercised under X11/Xvfb; this is not clean-install certification.

### Build and run

From the repository root, with network access for initial dependency setup:

```sh
npm ci --no-audit --no-fund
cargo fetch --locked
npm run build
cargo run --offline --locked -p arithfold
```

`npm run build` type-checks React, bundles local assets, and generates `web-dist/THIRD-PARTY.txt` from installed npm packages and the offline Cargo graph. Run it before building the desktop and after frontend changes. `cargo run` builds and launches the desktop app. Use a disposable OS profile and synthetic records for evaluation. Missing crates during notice generation usually mean the fetch used a different Cargo home or target.

For live frontend development after dependency setup, run `npm run tauri -- dev`. Do not expose the development server to untrusted networks. The debug executable is `target/debug/arithfold` (`.exe` on Windows). See [build and distribution checks](docs/BUILD.md); do not treat an unsigned development bundle as a release.

### First reconciliation

1. Open the project menu → **Manage projects** → **Open fresh demo**. Under **Records → Transactions**, inspect both sides. Alternatively choose **New project**, set the entity, account, and period, then import each source separately.
2. In **Reconciliation → Matching**, preview the rule. Check the sign convention, currency, date window, and reference namespace before running. Never mark generic descriptions as trusted IDs.
3. Run reconciliation. Inspect **Evidence** and the **Review Queue**. Compare proposed amounts with source rows; alternatives are not additive. A limited search is not proof that no other match exists.
4. Check **Balances**, review outstanding items, then use **Reports** to finalize and export.

## Development roadmap and limitations

> **Development status: 0.1.0.** Arithfold is not production release-ready. There is no verified installer, supported production upgrade path, or production update trust root, and native Windows packaging and runtime behavior remain unverified. The implemented workflows above are not a claim of full PRD acceptance. Start with synthetic records and a disposable OS profile.

The [V1.2 PRD](docs/prd/Arithfold_PRD_v1.2.md) remains the product specification. The open-source decision supersedes FR37 and proprietary purchase, licensing, and EULA prerequisites wherever referenced, including related FR42 terms. Update authenticity, privacy, support, redistribution obligations, financial invariants, and quality gates remain in scope; historical licensing language is not a runtime requirement.

| Milestone | Current position and remaining work |
| --- | --- |
| M1 · Bank reconciliation | Core workflow usable in development. Complete safety, recovery, independent quality, and Windows installation gates. |
| M2 · Complex reconciliation | Receivables, payouts, FX, rule composition, graph, and replay are implemented in part. Complete bounded-search, graph accessibility, large-data, and replay acceptance. No global optimality claim. |
| M3 · Additional workflows | Offline document extraction/OCR, expense review, purchase-order/receipt/invoice matching, adaptive suggestions with holdout monitoring, and portable templates are not delivered in the Rust app. |
| M4 · Distribution | Verify end-to-end latency, memory, cancellation, accessibility, signed updates, clean offline Windows and Linux installs, upgrades, and rollback. Complete independent evaluation and release review. Binary release remains on hold separate from source publication. |

## Architecture and verification

### Architecture

| Location | Responsibility |
| --- | --- |
| `core/` | Rust reconciliation, exact money arithmetic, parsing, rules, audit, reports, and SQLite transactions. Money uses integer minor units, with explicit rounding at defined boundaries. |
| `src-tauri/` | Tauri v2 desktop process, command dispatch, cancellation, native dialogs, and manual signed update verification. |
| `src/` | React and TypeScript interface bundled by Vite. Monetary values cross IPC as decimal strings, not floating-point numbers. |
| `tools/` | Notice generation, migration tests, and isolated visual regression driver. |
| `issuer/` | Separate offline update signer. Not a desktop dependency or a product licensing service. |
| `legacy/python/` | Historical Python reference implementation, scripts, and tests. Not shipped or required by the desktop build. |

SQLite is the authoritative local store. The former `arithfold/` package, Python scripts, and Python tests are retained under `legacy/python/` as historical reference material, not as the shipping application, required dependencies, or proof of Rust correctness. Linux uses Tauri's system webview, not the legacy Python/GTK UI.

### Verification

After setup, install Rust formatting and lint components if absent (`rustup component add rustfmt clippy`), then run:

```sh
npm run build
cargo fmt --all --check
cargo test --offline --locked --workspace
cargo clippy --offline --locked --workspace --all-targets -- -D warnings
node --test tools/notices.test.mjs tools/oss.test.mjs
```

At the open-source migration checkpoint, 62 Rust tests across 27 suites, three Node tests, the TypeScript/Vite build, and Linux debug smoke paths for project creation without credentials plus bank and receivables workflows in light and dark themes passed. Earlier in-repository synthetic tests covered 1,000 grouped cases. These are not independent quality estimates, accessibility certification, or cross-platform acceptance. Historical Python reference tests remain under `legacy/python/tests/` and are not part of the desktop build verification.

## Contributing, security, and licensing

### Contributing

Read [CONTRIBUTING.md](CONTRIBUTING.md) before proposing changes. See [AUTHORS.md](AUTHORS.md) for attribution and the [dependency audit](docs/reports/OSS-AUDIT.md) for redistribution obligations and release checks. The Python tree under `legacy/python/` is historical reference material; tests of it are not evidence for the Rust application.

### Security and privacy

Report sensitive issues through GitHub Private Vulnerability Reporting as described in [SECURITY.md](SECURITY.md); do not post vulnerabilities, exploit details, signing material, or live financial data publicly. Projects, backups, and exports reside in the application's local data directory and can contain sensitive information. Arithfold does not promise encryption at rest or secure deletion; use OS access controls and encrypted storage, and verify backup restoration separately. Signed update verification requires a configured trusted public key; no production update key or installer has been approved.

### License and branding

Arithfold source code is free software under the [GNU Affero General Public License, version 3 only](LICENSE), without warranty. Preserve applicable notices and provide corresponding source when distributing covered binaries. If you modify the program and users interact with that version remotely over a network, section 13 requires a prominent opportunity for those users to obtain its corresponding source at no charge. Third-party components retain their own terms. The license does not imply Zerolab endorsement of forks.

Zerolab permits redistribution of the original artwork as part of Arithfold and retains trademark rights. The code license does not grant rights to use the Arithfold or Zerolab marks. See [TRADEMARKS.md](TRADEMARKS.md).

<p align="center"><sub>Arithfold by Zerolab · <a href="https://aritfold.tech">aritfold.tech</a></sub></p>
