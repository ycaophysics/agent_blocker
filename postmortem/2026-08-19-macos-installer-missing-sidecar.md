# 2026-08-19 — macOS installer never built: sidecar missing at compile time

The `v0.1.0` GitHub Release workflow produced no macOS `.dmg`. The packaging
guard step failed on a clean runner before Tauri bundled anything. Windows
could still compile locally because a previous `tauri build` had already staged
`ysnc-enforcer-x86_64-pc-windows-msvc.exe`.

## What happened

`cargo test -p desktop --test packaging` compiles the desktop crate. That runs
`tauri_build::build()`, which requires

```
binaries/ysnc-enforcer-<rustc-target-triple>
```

to exist. The Release job ran that test *before* `npm run sidecar`. On
`macos-latest` (arm64) the missing file was `ysnc-enforcer-aarch64-apple-darwin`,
and the log ended with `resource path ... doesn't exist`.

A second, related hole: even after staging, a universal macOS build only wrote
`ysnc-enforcer-universal-apple-darwin`. Cargo still compiles each architecture
separately and looks up the arch-specific names. The lipo file alone is not
enough.

The bundle identifier `com.youshallnotcode.app` also ends in `.app`, which
collides with the macOS application bundle extension. No shipping Mac install
existed yet, so it was renamed to `com.youshallnotcode.gate`.

## Root cause

The packaging test was treated as a cheap JSON lint. Compiling a Tauri crate is
not cheap JSON: `bundle.externalBin` is a hard dependency of `tauri-build`.
Universal macOS has three names (intel, arm, lipo), not one.

## The fix

- Release workflow runs `npm run sidecar` before the packaging test.
- `build-sidecar.mjs` stages both per-arch binaries *and* the lipo when
  `TAURI_ENV_TARGET_TRIPLE=universal-apple-darwin`.
- Identifier is `com.youshallnotcode.gate`.
- After `tauri-action`, CI fails if the sidecar is not in the `.app` (macOS) or
  referenced from the generated WiX/NSIS sources (Windows).

## Prevention Checklist

- [ ] On a tree with `desktop/src-tauri/binaries/` empty, `npm run sidecar`
      then `cargo test -p desktop --test packaging` — never the test alone.
- [ ] Universal sidecar staging copies `ysnc-enforcer-x86_64-apple-darwin` and
      `ysnc-enforcer-aarch64-apple-darwin`, not only the `universal-apple-darwin`
      lipo.
- [ ] `identifier` in `tauri.conf.json` does not end with `.app`.
- [ ] After `tauri build`, the macOS app contains `Contents/MacOS/ysnc-enforcer`
      and the Windows WiX/NSIS sources mention `ysnc-enforcer`.
- [ ] Do not set `TAURI_ENV_TARGET_TRIPLE` on Windows (an empty triple stages
      the wrong filename).
