# Third-party dependencies and redistribution

Arithfold’s [source license](../LICENSE) does not replace third-party terms. The notes below cover the 0.1.0 development snapshot. They are not legal clearance for an installer. See the [build checklist](BUILD.md) before distributing binaries.

## Offline notices

Run `npm run build` after installing the [prerequisites](../README.md#getting-started). The app reads `web-dist/THIRD-PARTY.txt` locally. Supplemental notices in [licenses/](licenses/) are required build inputs.

`tools/notices.mjs` inspected the locked normal/build Cargo graph and production npm dependencies: 352 Linux x86-64 entries and 269 Windows x86-64 MSVC entries, zero automated missing-text flags for each. Re-run with the target triple, then regenerate for the actual build host because both commands write `web-dist/THIRD-PARTY.txt`. The Windows result is metadata only. The inventory is accessible offline in Settings.

## Distribution checks

- The two inventories contain 377 distinct package/version entries combined. No mandatory conflicting term was identified in the declared package metadata. Select MIT where explicitly offered as an alternative; use Apache-2.0 where offered instead of BSL-1.0 and retain the LLVM exception where applicable. Verify ambiguous slash expressions against the upstream files. Keep copyright, permission, attribution, disclaimers and applicable NOTICE texts. Preserve Unicode data notices, BSD non-endorsement conditions and Zlib alteration notices; satisfy both sides of `AND`. The four pre-existing supplemental texts in `docs/licenses/` matched their upstream copies after whitespace normalization. Bundled SQLite core is public domain, not its bindings.[6]
- **MPL review:** `cssparser 0.38.0`, `cssparser-macros 0.7.1`, `dtoa-short 0.3.5`, `option-ext 0.2.0` and `selectors 0.41.0` matched their Cargo.lock archive checksums. No secondary-license incompatibility marker was found outside license/copying files. MPL §§1.12 and 3.1–3.4 allow a larger work with AGPLv3 subject to the covered-file obligations. Keep the MPL notices, offer the exact covered source including modifications and tell recipients how to obtain it. Do not replace upstream terms with the root license.[2]
- **Windows loader notice corrected:** `webview2-com-sys 0.39.1` links the static Microsoft loader on MSVC. All nine x86, x64 and ARM64 loader files matched the official SDK 1.0.3800.47 package byte for byte. The Rust wrapper's MIT notice did not cover this payload. The generator now includes the [SDK license and notices](licenses/webview2-sdk-1.0.3800.47.txt), including the binary redistribution and non-endorsement conditions. The Windows metadata test passed and both upstream texts were found in the generated file. Recheck on dependency changes.[9]
- **Evergreen Runtime not cleared:** the configured offline installer is separate from the SDK. Microsoft documents offline bundling, but runtime §§2 and 9 require direct sourcing, primary functionality, protective terms, indemnity review and applicable end-user notices. Check SmartScreen behavior and disclosures, applicable update notices, and keep Microsoft terms separate from AGPL code. Do not impose extra restrictions on Arithfold recipients. Obtain a decision on compliance before packaging; no Microsoft terms were accepted on the owner's behalf.[3][8]
- **Installer and native payloads:** NSIS generally uses zlib/libpng terms, with exceptions including bzip2 and CPL-1.0 LZMA. Identify the actual compressor and plugins, retain their terms and check source obligations. Inspect the Linux bundle for added plugins and distinguish redistributed libraries from host-provided system dependencies. Do not infer permission from an empty missing-text list.[4]
- **Binary source delivery:** for downloads, provide matching corresponding source including build scripts alongside each binary at no additional charge, and applicable installation information. Keep source and license access independent of credentials. Review section 13 if a modified version supports remote network interaction.[5]

## Sources

[2] https://www.mozilla.org/en-US/MPL/2.0 — Mozilla Public License, version 2.0
[3] https://learn.microsoft.com/en-us/microsoft-edge/webview2/concepts/distribution — Distribute your app and the WebView2 Runtime - Microsoft Edge Developer documentation | Microsoft Learn
[4] https://nsis.sourceforge.io/License — License - NSIS
[5] https://www.gnu.org/licenses/agpl-3.0.html — GNU Affero General Public License - GNU Project
[6] https://sqlite.org/copyright.html — SQLite Copyright
[8] https://developer.microsoft.com/microsoft-edge/api/eula/webview2 — Microsoft Edge WebView2 Runtime: Evergreen license terms

[9] https://api.nuget.org/v3-flatcontainer/microsoft.web.webview2/1.0.3800.47/microsoft.web.webview2.1.0.3800.47.nupkg — Microsoft.Web.WebView2 1.0.3800.47 SDK package, LICENSE.txt and NOTICE.txt
