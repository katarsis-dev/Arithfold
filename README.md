# Arithfold by Zerolab

Arithfold is an offline desktop application for reconciling bank statements, ledgers, invoices and payout batches. It helps a reviewer answer three questions: Which records belong together? What is still outstanding? What evidence supports each decision?

**Development build 0.1.0 · not a production release.** Maintained by Zerolab. Source code is licensed under [GNU AGPL version 3 only](LICENSE) (`AGPL-3.0-only`). No account, activation, trial, device binding or paid feature tier. Start with synthetic records. There is no verified installer or supported production upgrade path yet.

## What works today

- **Import and inspect:** map CSV, TSV and XLSX columns, preview amounts, reuse mappings, quarantine invalid rows and inspect source evidence. Record opening outstanding items separately from bank statement controls.
- **Match and review:** preview or run versioned rules. Only eligible, unique, trusted exact bank matches can post automatically. Competing matches, approximate scores, grouped proposals and incomplete searches are not permission to post. Review exceptions, inspect contributions and trace amounts through a focused graph or table.
- **Reconcile more than one-to-one payments:** review partial payments, credits, split allocations, documented currency conversions, and payout sales, fees, refunds and deposits. A missing fee is a discrepancy, not a fabricated transaction.
- **Check decisions:** compare a candidate rule against a frozen run without changing the ledger. Optional reviewed bank labels support error comparisons. Reverse confirmed allocations with linked compensating entries rather than rewriting the original.
- **Close and recover:** freeze a period snapshot, export CSV, XLSX or PDF, inspect history and restore a verified backup as a separate project. A close preserves unresolved balances; it does not certify that the accounts agree.

These are implemented workflows, not a claim of full PRD acceptance. See [current evidence](docs/reports/PROGRESS.md) and the [user guide](docs/GUIDE.md).

## Screenshots

Synthetic development build:

![Arithfold bank reconciliation and statement balances](docs/screenshots/tauri-bank.png)

![Arithfold records, review queue and source evidence](docs/screenshots/tauri-records.png)

## Install and run from source

Start with the complete source snapshot, including the lockfiles and `docs/licenses/`. Install Git, stable Rust with Cargo, Node.js 22.12+ with npm (the locked Vite also accepts Node 20.19.x), and the [Tauri v2 platform prerequisites](https://v2.tauri.app/start/prerequisites/). The local Tauri CLI is locked in npm; a global CLI is unnecessary.

- **Windows:** MSVC C++ build tools, Windows SDK and WebView2. Use a native Windows build environment. The Windows dependency inventory is metadata only. Native build, installation, offline runtime and upgrade tests are [outstanding](docs/BUILD.md#windows-release-checklist--outstanding).
- **Linux:** install the distribution's C/C++ toolchain, pkg-config, WebKitGTK 4.1 development libraries and other Tauri prerequisites. The Linux debug app has been exercised under X11/Xvfb; this is not clean-install certification.

From the repository root, with network access for initial dependency setup, run the following. This builds a local executable, not an installer. Use a disposable OS profile or synthetic project for evaluation.

```sh
npm ci --no-audit --no-fund
cargo fetch --locked
npm run build
cargo run --offline --locked -p arithfold
```

`cargo run` builds and launches the desktop app. `npm run build` type-checks React, bundles local assets and generates `web-dist/THIRD-PARTY.txt` from installed npm packages and the offline Cargo graph. Run it before building the desktop and after frontend changes. Missing crates during notice generation usually mean the fetch used a different Cargo home or target. The debug executable is `target/debug/arithfold` (`.exe` on Windows). For live frontend development use `npm run tauri -- dev` after dependency setup. Do not expose the development server to untrusted networks.

The reconciliation engine does not require a server or network connection. This is not a guarantee that the OS or embedded webview never contacts its vendor. Windows runtime behavior and required notices still need verification. Building packages can require additional cached platform tools and downloads. See [build and distribution checks](docs/BUILD.md); do not treat an unsigned development bundle as a release.

## First reconciliation

1. Open the project menu → **Manage projects** → **Open fresh demo**. Under **Records → Transactions**, inspect both sides. Alternatively choose **New project**, set the entity, account and period, then import each source separately.
2. In **Reconciliation → Matching**, preview the rule. Check the sign convention, currency, date window and reference namespace before running. Never mark generic descriptions as trusted IDs.
3. Run reconciliation. Inspect **Evidence** and the **Review Queue**. Compare the proposed amounts with source rows; alternatives are not additive. A limited search is not proof that no other match exists.
4. Check **Balances**, review outstanding items, then use **Reports** to finalize and export. Back up before upgrades or significant changes and test restoration separately.

Projects reside in the application's local data directory. Source data, backups and exports can contain sensitive information. The app does not promise encryption at rest or secure deletion. Use OS access controls and encrypted storage. [Security and private reporting](SECURITY.md).

## Architecture

| Location | Responsibility |
| --- | --- |
| `core/` | Rust reconciliation, exact money arithmetic, parsing, rules, audit, reports and SQLite transactions. Money uses integer minor units, with explicit rounding at defined boundaries. |
| `src-tauri/` | Tauri v2 desktop process, command dispatch, cancellation, native dialogs and manual signed update verification. |
| `src/` | React and TypeScript interface bundled by Vite. Monetary values cross IPC as decimal strings, not floating-point numbers. |
| `tools/` | Notice generation, migration tests and isolated visual regression driver. |
| `issuer/` | Separate offline update signer. Not a desktop dependency or a product licensing service. |
| `legacy/python/` | Historical Python reference implementation, scripts and tests. Not shipped or required by the desktop build. |

SQLite is the authoritative local store. The former `arithfold/` package, Python scripts and Python tests are retained under `legacy/python/` as historical reference material, not as the shipping application, dependencies or proof of Rust correctness. Linux uses Tauri's system webview, not the legacy Python/GTK UI.

## Verification

After setup, install Rust formatting and lint components if absent (`rustup component add rustfmt clippy`), then run:

```sh
cargo fmt --all --check
cargo test --offline --locked --workspace
cargo clippy --offline --locked --workspace --all-targets -- -D warnings
node --test tools/notices.test.mjs tools/oss.test.mjs
npm run build
```

The migration checkpoint passed 62 Rust tests and three Node tests. Linux debug smoke tests exercised project creation without credentials, bank and receivables workflows in light and dark themes. Earlier in-repository synthetic tests covered 1,000 grouped cases. These are not independent quality estimates, accessibility certification or cross-platform acceptance. Historical Python reference tests remain under `legacy/python/tests/` and are not part of the desktop build verification.

## Roadmap and limitations

The [V1.2 PRD](docs/prd/Arithfold_PRD_v1.2.md) remains the product specification. The open-source decision supersedes FR37 product licensing and proprietary purchase/EULA prerequisites wherever referenced, including FR42. Update authenticity, privacy, support, redistribution obligations, financial invariants and quality gates remain in scope. Historical licensing language is not a runtime requirement.

| Milestone | Current position and remaining work |
| --- | --- |
| M1 · Bank reconciliation | Core workflow usable in development. Complete safety, recovery, independent quality and Windows installation gates. |
| M2 · Complex reconciliation | Receivables, payouts, FX, rule composition, graph and replay are implemented in part. Complete bounded-search, graph accessibility, large-data and replay acceptance. No global optimality claim. |
| M3 · Additional workflows | Offline document extraction/OCR, expense review, purchase-order/receipt/invoice matching, adaptive suggestions with holdout monitoring and portable templates are not delivered in the Rust app. |
| M4 · Distribution | Verify end-to-end latency, memory, cancellation, accessibility, signed updates, clean offline Windows and Linux installs, upgrades and rollback. Complete independent evaluation and release review. |

## Contributing and licensing

Read [CONTRIBUTING.md](CONTRIBUTING.md) before proposing changes. See [AUTHORS.md](AUTHORS.md) for attribution and the [dependency audit](docs/reports/OSS-AUDIT.md) for redistribution obligations and release checks.

Arithfold source code is free software under the [GNU Affero General Public License, version 3 only](LICENSE), without warranty. Preserve applicable notices and provide corresponding source when distributing covered binaries. If you modify the program and users interact with that version remotely over a network, section 13 requires a prominent opportunity for those users to obtain its corresponding source at no charge. Third-party components retain their own terms. The license does not imply Zerolab endorsement of forks.

**Branding:** Zerolab permits redistribution of the original artwork as part of Arithfold and retains trademark rights. The code license does not grant rights to use the Arithfold or Zerolab marks. See [TRADEMARKS.md](TRADEMARKS.md).
