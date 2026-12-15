import { execFileSync } from "node:child_process";
import { readFileSync, readdirSync, mkdirSync, writeFileSync } from "node:fs";
import { join, dirname } from "node:path";
const read = (p) => readFileSync(p, "utf8");
const run = (cmd, ...args) =>
  execFileSync(cmd, args, { encoding: "utf8", maxBuffer: 64 * 1024 ** 2 });
const target =
  process.argv[2] ||
  process.env.TAURI_ENV_TARGET_TRIPLE ||
  run("rustc", "-vV")
    .match(/^host: (.+)$/m)[1]
    .trim();
const cargo = (what, ...args) =>
  run("cargo", what, "--offline", "--locked", ...args);
const metadata = JSON.parse(
  cargo("metadata", "--format-version=1", "--filter-platform", target),
);
const graph = new Set(
  cargo(
    "tree",
    "-p",
    "arithfold",
    "--edges",
    "normal,build",
    "--target",
    target,
    "--prefix",
    "none",
    "--format",
    "{p}",
  )
    .split(/\r?\n/)
    .map((line) => line.split(" ").slice(0, 2).join(" ")),
);
const entries = [];
const documents = new Map();
const gaps = [];
// Some crates publish no license file in their tarball. Bind upstream copies to exact versions.
const supplemental = new Map([
  ["alloc-stdlib@0.3.0", "alloc"],
  ["dlopen2@0.8.2", "dlopen"],
  ["dlopen2_derive@0.4.3", "dlopen"],
  ["selectors@0.41.0", "stylo"],
  ["webview2-com@0.39.1", "webview"],
  ["webview2-com-sys@0.39.1", "webview"],
  ["webview2-com-macros@0.8.1", "webview"],
]);
function register(kind, name, version, license, dir) {
  const label = `${kind} ${name}@${version}`;
  const refs = [];
  for (const f of readdirSync(dir, { withFileTypes: true }).sort((a, b) =>
    a.name < b.name ? -1 : a.name > b.name ? 1 : 0,
  )) {
    if (
      !f.isFile() ||
      !/^(licen[cs]e|notice|copyright|copying|unlicense)([_.-]|$)/i.test(f.name)
    )
      continue;
    const text = read(join(dir, f.name)).replace(/\r\n/g, "\n").trim();
    if (!text) continue;
    if (!documents.has(text)) documents.set(text, documents.size + 1);
    refs.push(documents.get(text));
  }
  const extra = supplemental.get(`${name}@${version}`);
  if (kind === "Cargo" && extra && !refs.length) {
    const text = read(`docs/licenses/${extra}.txt`)
      .replace(/\r\n/g, "\n")
      .trim();
    if (!documents.has(text)) documents.set(text, documents.size + 1);
    refs.push(documents.get(text));
  }
  if (!refs.length || !license) gaps.push(label);
  // The Microsoft loader bundled in the crate is not covered by the Rust wrapper's MIT notice.
  if (kind === "Cargo" && name === "webview2-com-sys") {
    if (version !== "0.39.1")
      throw Error("Recheck the bundled WebView2 SDK loader notices");
    const sdk = read("docs/licenses/webview2-sdk-1.0.3800.47.txt")
      .replace(/\r\n/g, "\n")
      .trim();
    if (
      !sdk.includes("NOTICES AND INFORMATION") ||
      !sdk.includes("Copyright (C) Microsoft Corporation")
    )
      throw Error("Incomplete WebView2 SDK notices");
    license = `${license} (bindings) AND BSD-3-Clause (SDK loader)`;
    documents.set(sdk, documents.size + 1);
    refs.push(documents.get(sdk));
  }
  entries.push(
    `${label} | ${license || "REVIEW LICENSE"} | ${refs.map((n) => "[" + n + "]").join(", ") || "REVIEW TEXT"}`,
  );
}
for (const p of metadata.packages
  .filter((p) => p.source && graph.has(`${p.name} v${p.version}`))
  .sort((a, b) => (a.id < b.id ? -1 : 1)))
  register("Cargo", p.name, p.version, p.license, dirname(p.manifest_path));
const lock = JSON.parse(read("package-lock.json"));
for (const [dir, p] of Object.entries(lock.packages)) {
  if (!dir || p.dev) continue;
  const actual = JSON.parse(read(join(dir, "package.json")));
  if (actual.version !== p.version) throw Error("Run npm ci for " + dir);
  register("npm", actual.name, p.version, p.license || actual.license, dir);
}
const output = [
  `Arithfold by Zerolab ${lock.version} | ${target}`,
  "Locked desktop dependencies including Rust build dependencies. Separate redistribution review required for OS libraries, WebView installer, bundler assets and embedded native code.",
  "SQLite core: public domain. https://sqlite.org/copyright.html",
  ...entries.sort(),
  "",
  "Review missing package notices:",
  ...gaps.sort(),
  ...Array.from(documents, ([text, n]) => `\n[${n}]\n${text}`),
].join("\n");
mkdirSync("web-dist", { recursive: true });
writeFileSync("web-dist/THIRD-PARTY.txt", output + "\n");
console.log(
  target,
  entries.length,
  "packages;",
  gaps.length,
  "review gaps:",
  gaps.join(", "),
);
