import { execFileSync } from "node:child_process";
import { readFileSync } from "node:fs";
import assert from "node:assert/strict";
import test from "node:test";
test("offline inventory matches release graph and avoids local paths", () => {
  const generate = () =>
    execFileSync(process.execPath, ["tools/notices.mjs"], { encoding: "utf8" });
  const read = () => readFileSync("web-dist/THIRD-PARTY.txt", "utf8");
  generate();
  const text = read();
  generate();
  assert.equal(read(), text);
  const sdk = readFileSync("docs/licenses/webview2-sdk-1.0.3800.47.txt", "utf8")
    .replace(/\r\n/g, "\n")
    .trim();
  assert.equal(text.includes(sdk), text.includes("Cargo webview2-com-sys@"));
  for (const name of ["react-dom", "react", "scheduler", "@tauri-apps/api"])
    assert.ok(
      text.includes(
        name +
          "@" +
          JSON.parse(readFileSync(`node_modules/${name}/package.json`)).version,
      ),
    );
  for (const name of [
    "tauri@",
    "rusqlite@",
    "pdf-writer@",
    "ed25519-dalek@",
    "Permission is hereby granted",
  ])
    assert.ok(text.includes(name), name);
  for (const name of [
    "arithfold-update-signer",
    process.cwd(),
    "@tauri-apps/cli@",
    "openpyxl",
    "REVIEW TEXT",
    "REVIEW LICENSE",
  ])
    assert.ok(!text.includes(name), name);
});
