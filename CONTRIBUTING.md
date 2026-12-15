# Contributing to Arithfold

Zerolab maintains Arithfold. Prepare focused changes for review. For sensitive reports use [GitHub Private Vulnerability Reporting](SECURITY.md), not issues or pull requests.

By submitting a code contribution you confirm you have the right to provide it under GNU AGPL version 3 only, the [project license](LICENSE). Retain upstream copyright and license notices. Flag new dependency terms, asset provenance and redistribution requirements for review. Do not include proprietary samples or customer data. For artwork, document the creator, license and redistribution permission separately; see [branding policy](TRADEMARKS.md).

## Development

1. Follow the [setup](README.md#install-and-run-from-source) and [locked build](docs/BUILD.md). Read the relevant [PRD](docs/prd/Arithfold_PRD_v1.2.md) section and the [open-source scope override](README.md#roadmap-and-limitations). Keep the Rust/Tauri/React/TypeScript/SQLite architecture. Python is historical reference only.
2. Work on a focused branch. Start a bug fix with a failing synthetic regression. Preserve the golden expected results. Report disagreements rather than changing expected values to fit the implementation.
3. Keep money exact, preserve record lineage and rollback, and never broaden automatic posting beyond PRD §5.5. Reversals must link compensating entries. Treat imported files as untrusted. Do not add network dependencies for reconciliation, credential gates or telemetry.
4. Run the [verification commands](README.md#verification). For UI or IPC changes, exercise the native workflow with synthetic data. State the tested OS and any checks you could not run. Tests of the Python reference are not evidence for the Rust application.
5. Review `git status`, `git diff --check` and staged changes. Include relevant lockfile and notice changes, not caches, generated bundles, credentials, backups, screenshots of real accounts or machine-specific paths.

Explain the problem, relevant FR or invariant, user-visible behavior, test commands and results, and any recovery or compatibility implications. Clarify financial policy or threshold changes with maintainers before implementing them. A passing build does not authorize a release.
