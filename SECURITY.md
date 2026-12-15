# Security and privacy

Arithfold is pre-release. No version is currently supported for production financial data. No response time or patch schedule is guaranteed.

## Report privately

Use **GitHub Private Vulnerability Reporting** on the official Arithfold repository. Never share vulnerabilities, exploit details, financial records, signing material or unredacted diagnostics in public issues, pull requests or discussions. If the private reporting button is unavailable, do not publish details. You may ask the maintainers to enable private reporting without disclosing any vulnerability information.

### GitHub Private Vulnerability Reporting

Once enabled on the official public repository, sign in to GitHub, open **Security and quality → Advisories → Report a vulnerability**, review this policy, complete the private form and choose **Submit report**. Follow up in the private advisory rather than opening a public issue.[1][7]

Include the affected commit/version, OS and architecture, impact, steps using synthetic inputs, expected and actual behavior, and any workaround. Report silent misallocation, incorrect balances, audit or backup corruption and update-verification failures as integrity concerns. Stop using affected projects and preserve a protected copy for recovery. Never send a live project database.

## Local safety

- The desktop works offline. Protect the app-data directory, original imports, backups, diagnostic exports and temporary files with OS permissions and disk encryption. Local audit history does not defend against an administrator rewriting the database. Deletion is not secure erasure.
- Preview diagnostics and redact identifying details before sharing. Use disposable profiles and synthetic data for testing. Do not enable debug smoke automation against a working profile.
- Back up and verify restoration before updating. Manual verification checks a signed manifest and installer; it does not install anything. Without a configured trusted public key the app cannot verify an update. Never bypass a failed check. No official release key or installer has been approved.
- Keep signing secrets outside the repository and build environment. For suspected exposure, stop distribution, notify Zerolab privately and revoke or rotate affected material before relying on new signatures. Removing a file from Git is not remediation by itself.

## Maintainer setup and launch check

1. Assign a Zerolab triage owner and backup. Monitor GitHub security advisory notifications. The intended channel is not verified until the launch check succeeds.
2. GitHub provides this feature for public repositories. At an authorized launch, a repository administrator opens **Settings → Security and quality → Advanced Security → Private vulnerability reporting → Enable**.[1][7]
3. From a signed-in account without admin or security privileges, confirm that the private form opens. With prior coordination, submit a clearly marked synthetic test without secrets. Confirm maintainers receive the notification, can respond privately and can close the test without publishing an advisory. Record the date and outcome; do not claim the channel is active before this check succeeds.

## Sources

[1] https://docs.github.com/en/code-security/how-tos/report-and-fix-vulnerabilities/report-privately — Privately reporting a security vulnerability - GitHub Docs
[7] https://docs.github.com/en/code-security/how-tos/report-and-fix-vulnerabilities/configure-vulnerability-reporting/configure-for-a-repository — GitHub: Configuring private vulnerability reporting
