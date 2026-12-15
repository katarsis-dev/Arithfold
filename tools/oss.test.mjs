import { readFileSync } from "node:fs";
import test from "node:test";
import assert from "node:assert/strict";
const read = (path) => readFileSync(path, "utf8");
test("no entitlement commands, keys, storage or UI gates in the desktop", () => {
  for (const file of [
    "src/main.tsx",
    "src-tauri/build.rs",
    "src-tauri/src/main.rs",
    "src-tauri/src/offline.rs",
    "core/src/studio/recovery.rs",
    "core/src/trust.rs",
    "issuer/src/main.rs",
  ]) {
    assert.ok(
      !/entitlement|license_status|import_license|verify_license|require_license|license\.sqlite|aflicense|license-v1|ARITHFOLD_LICENSE_PUBLIC|info\?*\.license/i.test(
        read(file),
      ),
      file,
    );
  }
});
test("AGPL version is consistent and full terms are included", () => {
  assert.equal(JSON.parse(read("package.json")).license, "AGPL-3.0-only");
  for (const file of [
    "core/Cargo.toml",
    "issuer/Cargo.toml",
    "src-tauri/Cargo.toml",
  ])
    assert.match(read(file), /^license\s*=\s*"AGPL-3.0-only"/m);
  assert.match(
    read("LICENSE"),
    /GNU AFFERO GENERAL PUBLIC LICENSE[\s\S]+13\. Remote Network Interaction[\s\S]+END OF TERMS AND CONDITIONS/,
  );
});
