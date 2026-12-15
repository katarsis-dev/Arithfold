// Run only inside the dedicated synthetic Xvfb session, never the user's desktop.
import { spawn, execFileSync } from "node:child_process";
import { createInterface } from "node:readline";
import { mkdtempSync, mkdirSync } from "node:fs";
import assert from "node:assert/strict";
const width = Number(process.argv[2]);
assert([1280, 1920].includes(width));
assert.equal(process.env.AF_TEST_XVFB, "1");
mkdirSync(".local/tmp", { recursive: true });
const frames = new Set();
for (const theme of ["Light", "Dark"]) {
  const home = mkdtempSync(process.cwd() + "/.local/tmp/ui-");
  const out = ".local/screens";
  mkdirSync(out, { recursive: true });
  const child = spawn("target/debug/arithfold", [], {
    env: {
      ...process.env,
      GDK_BACKEND: "x11",
      XDG_DATA_HOME: home + "/data",
      XDG_CONFIG_HOME: home + "/config",
      XDG_CACHE_HOME: home + "/cache",
      ARITHFOLD_SMOKE: "1",
      ARITHFOLD_SMOKE_THEME: theme,
      ARITHFOLD_FRAMES: String(width),
      LD_LIBRARY_PATH: process.cwd() + "/.local/webkit/usr/lib",
    },
    timeout: 60000,
  });
  const exit = new Promise((resolve) => child.on("exit", resolve));
  for await (const line of createInterface({ input: child.stderr })) {
    if (!/^FRAME:[a-z]+-(light|dark)$/.test(line)) {
      console.error(line);
      continue;
    }
    const name = line.slice(6);
    const file = `${out}/${name}-${width}.png`;
    const wid = execFileSync(
      "xdotool",
      [
        "search",
        "--onlyvisible",
        "--pid",
        String(child.pid),
        "--name",
        "Arithfold",
      ],
      { encoding: "utf8" },
    )
      .trim()
      .split("\n")
      .at(-1);
    assert(/^\d+$/.test(wid));
    execFileSync("magick", ["import", "-window", wid, file]);
    assert.equal(
      execFileSync("magick", ["identify", "-format", "%wx%h", file], {
        encoding: "utf8",
      }),
      `${width}x${(width * 9) / 16}`,
    );
    frames.add(name);
  }
  assert.equal(await exit, 0);
}
assert.equal(frames.size, 16);
console.log(width, frames.size, "frames");
