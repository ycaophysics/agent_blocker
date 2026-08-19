/**
 * Builds ysnc-enforcer and stages it as a Tauri sidecar.
 *
 * Without this, `tauri build` produced an installer containing only the GUI:
 * the app would show LOCKED on a clean machine while every coding agent kept
 * running. The sidecar is declared in tauri.conf.json (bundle.externalBin), and
 * Tauri only bundles a file named <name>-<target-triple>.
 */

import { execFileSync } from "node:child_process";
import { chmodSync, copyFileSync, existsSync, mkdirSync, statSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
const desktopDir = resolve(here, "..");
const repoRoot = resolve(desktopDir, "..");
const outDir = join(desktopDir, "src-tauri", "binaries");

function hostTriple() {
  const output = execFileSync("rustc", ["-vV"], { encoding: "utf8" });
  const line = output.split("\n").find((row) => row.startsWith("host:"));
  if (!line) {
    throw new Error("could not read the host target triple from `rustc -vV`");
  }
  return line.replace("host:", "").trim();
}

/** Builds for one concrete triple and returns the path to the binary. */
function buildFor(triple, host) {
  const args = ["build", "--release", "-p", "ysnc-enforcer"];
  if (triple !== host) {
    args.push("--target", triple);
  }
  console.log(`[sidecar] cargo ${args.join(" ")}`);
  execFileSync("cargo", args, { cwd: repoRoot, stdio: "inherit" });

  const exeSuffix = triple.includes("windows") ? ".exe" : "";
  const built =
    triple === host
      ? join(repoRoot, "target", "release", `ysnc-enforcer${exeSuffix}`)
      : join(repoRoot, "target", triple, "release", `ysnc-enforcer${exeSuffix}`);
  if (!existsSync(built)) {
    throw new Error(`cargo reported success but ${built} is missing`);
  }
  return built;
}

function main() {
  const triple = process.env.TAURI_ENV_TARGET_TRIPLE || hostTriple();
  const host = hostTriple();
  mkdirSync(outDir, { recursive: true });

  // A universal macOS app needs a universal sidecar: cargo cannot target it, so
  // build both architectures and lipo them together. tauri-build still compiles
  // once per arch and looks for the arch-specific names, so those must exist too.
  if (triple === "universal-apple-darwin") {
    const intel = stageNamed(buildFor("x86_64-apple-darwin", host), "x86_64-apple-darwin");
    const arm = stageNamed(buildFor("aarch64-apple-darwin", host), "aarch64-apple-darwin");
    const staged = join(outDir, "ysnc-enforcer-universal-apple-darwin");
    execFileSync("lipo", ["-create", "-output", staged, intel, arm], {
      stdio: "inherit",
    });
    chmodSync(staged, 0o755);
    console.log(`[sidecar] staged ${staged} (${statSync(staged).size} bytes, universal)`);
    return;
  }

  const built = buildFor(triple, host);
  const exeSuffix = triple.includes("windows") ? ".exe" : "";
  const staged = stageNamed(built, triple, exeSuffix);
  console.log(`[sidecar] staged ${staged} (${statSync(staged).size} bytes)`);
}

function stageNamed(built, triple, exeSuffix = "") {
  const staged = join(outDir, `ysnc-enforcer-${triple}${exeSuffix}`);
  copyFileSync(built, staged);
  if (!triple.includes("windows")) {
    chmodSync(staged, 0o755);
  }
  return staged;
}

main();
