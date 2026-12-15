# Open-source migration audit · 2026-12-15

Scope: standalone Arithfold source snapshot maintained by Zerolab. This is a technical review, not a legal opinion or authorization to publish.

## What changed

- Project code is offered under `AGPL-3.0-only`. The root [LICENSE](../LICENSE) is byte-identical to [GNU's text](https://www.gnu.org/licenses/agpl-3.0.txt), SHA-256 `0d96a4ff68ad6d4b6f1f30f713b18d5184912ba8dd389f86aa7710db079abcb0`. Rust packages, npm metadata, and the offline About panel use that version.
- The original PRD is unchanged. FR37 and purchase, license recovery, issuer and proprietary EULA prerequisites are superseded, including related parts of FR42 and release gates. This is not a pass for the original commercial requirements. Privacy, diagnostics, signed updates, support and quality gates remain. The engineering instructions record the open-source override and require explicit authorization for development.
- Removed product-key input, entitlement signing and verification, license import/status commands, storage access, creation gate and associated UI, sample and reference-only Python checks. No active trial or device-binding mechanism was found. Existing local entitlement files are ignored, not removed. No project-data conversion is required by this change.
- `issuer/` now builds only `arithfold-update-signer`. The artifact digest, Ed25519 manifest and artifact verification, version and platform checks remain independent of product access. Without a trusted public key, update verification is unavailable. No production key was used.

## Repository and history

- Prepared from the working source files, without private Git objects, configuration, contact metadata or build caches. [Attribution](../AUTHORS.md) is preserved separately. A redacted secret scan is a heuristic, not a guarantee of absence. Recheck the exact tree and commit metadata before any publication.
- **Asset provenance:** the two historical screenshots show synthetic demonstration data. Both `src/assets/symbol-*.svg` files match the supplied kit. The `src-tauri/icons/` files are separate assets. Zerolab authorizes redistribution of the original artwork as part of Arithfold and retains trademark rights. See [branding policy](../TRADEMARKS.md).
- Exclude the original logo ZIP, caches, financial files and build outputs. Do not upload the workspace wholesale. Retain the Python source and its notices for reference only; do not distribute Python binaries as part of the application.

## Third-party terms

`tools/notices.mjs` inspected the locked normal/build Cargo graph and production npm dependencies: 352 Linux x86-64 entries and 269 Windows x86-64 MSVC entries, zero automated missing-text flags for each. Re-run with the target triple, then regenerate for the actual build host because both commands write `web-dist/THIRD-PARTY.txt`. The Windows result is metadata only. The inventory is accessible offline in Settings.

- The two inventories contain 377 distinct package/version entries combined. No mandatory conflicting term was identified in the declared package metadata. Select MIT where explicitly offered as an alternative; use Apache-2.0 where offered instead of BSL-1.0 and retain the LLVM exception where applicable. Verify ambiguous slash expressions against the upstream files. Keep copyright, permission, attribution, disclaimers and applicable NOTICE texts. Preserve Unicode data notices, BSD non-endorsement conditions and Zlib alteration notices; satisfy both sides of `AND`. The four pre-existing supplemental texts in `docs/licenses/` matched their upstream copies after whitespace normalization. Bundled SQLite core is public domain, not its bindings.[6]
- **MPL review:** `cssparser 0.38.0`, `cssparser-macros 0.7.1`, `dtoa-short 0.3.5`, `option-ext 0.2.0` and `selectors 0.41.0` matched their Cargo.lock archive checksums. No secondary-license incompatibility marker was found outside license/copying files. MPL §§1.12 and 3.1–3.4 allow a larger work with AGPLv3 subject to the covered-file obligations. Keep the MPL notices, offer the exact covered source including modifications and tell recipients how to obtain it. Do not replace upstream terms with the root license.[2]
- **Windows loader notice corrected:** `webview2-com-sys 0.39.1` links the static Microsoft loader on MSVC. All nine x86, x64 and ARM64 loader files matched the official SDK 1.0.3800.47 package byte for byte. The Rust wrapper's MIT notice did not cover this payload. The generator now includes the [SDK license and notices](licenses/webview2-sdk-1.0.3800.47.txt), including the binary redistribution and non-endorsement conditions. The Windows metadata test passed and both upstream texts were found in the generated file. Recheck on dependency changes.[9]
- **Evergreen Runtime not cleared:** the configured offline installer is separate from the SDK. Microsoft documents offline bundling, but runtime §§2 and 9 require direct sourcing, primary functionality, protective terms, indemnity review and applicable end-user notices. Check SmartScreen behavior and disclosures, applicable update notices, and keep Microsoft terms separate from AGPL code. Do not impose extra restrictions on Arithfold recipients. Obtain a decision on compliance before packaging; no Microsoft terms were accepted on the owner's behalf.[3][8]
- **Installer and native payloads:** NSIS generally uses zlib/libpng terms, with exceptions including bzip2 and CPL-1.0 LZMA. Identify the actual compressor and plugins, retain their terms and check source obligations. Inspect the Linux bundle for added plugins and distinguish redistributed libraries from host-provided system dependencies. Do not infer permission from an empty missing-text list. Historical `docs/NOTICES.txt` is not the desktop inventory.[4]
- **Binary source delivery:** for downloads, provide matching corresponding source including build scripts alongside each binary at no additional charge, and applicable installation information. Keep source and license access independent of credentials. Review section 13 if a modified version supports remote network interaction.[5]

## Regression and publication gates

62 Rust tests across 27 suites, formatting, Clippy with warnings denied, three Node tests, TypeScript/Vite and the Linux debug build passed. The earlier 63-test count included a retired entitlement test. Four isolated native journeys tested both themes at 1280×720 and 1920×1080 (32 frames), including the AGPL display, ordinary project creation, removed commands, bank and receivables workflows. A fifth journey with a directory occupying the obsolete entitlement database path succeeded and left it untouched. Tests do not establish Windows behavior or production signing.

**Source review:** Zerolab confirmed its rights to distribute the existing source code and documentation under AGPL-3.0-only. The artwork permission is separate. Third-party terms remain in effect. [GitHub Private Vulnerability Reporting](../SECURITY.md) is the intended security channel; activation and notification testing require the official public repository. Source publication requires separate approval.

**Binary release: HOLD, separate from source publication.** Native Windows installation, runtime notices, update and rollback, clean Linux installation, independent evaluation and release approval are outstanding. Follow the [Windows checklist](BUILD.md#windows-release-checklist--outstanding). No Windows executable or installer was tested in this review.

## Sources

[2] https://www.mozilla.org/en-US/MPL/2.0 — Mozilla Public License, version 2.0
[3] https://learn.microsoft.com/en-us/microsoft-edge/webview2/concepts/distribution — Distribute your app and the WebView2 Runtime - Microsoft Edge Developer documentation | Microsoft Learn
[4] https://nsis.sourceforge.io/License — License - NSIS
[5] https://www.gnu.org/licenses/agpl-3.0.html — GNU Affero General Public License - GNU Project
[6] https://sqlite.org/copyright.html — SQLite Copyright
[8] https://developer.microsoft.com/microsoft-edge/api/eula/webview2 — Microsoft Edge WebView2 Runtime: Evergreen license terms

[9] https://api.nuget.org/v3-flatcontainer/microsoft.web.webview2/1.0.3800.47/microsoft.web.webview2.1.0.3800.47.nupkg — Microsoft.Web.WebView2 1.0.3800.47 SDK package, LICENSE.txt and NOTICE.txt
