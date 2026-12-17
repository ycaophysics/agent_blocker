# Agent notes

This is **You Shall Not Code**, a Tauri desktop commitment gate. Closing the window does not unlock tools; a background enforcer does.

- Product UI is in `desktop/`. Use shadcn/ui components under `desktop/src/components/ui/`. Follow `DESIGN.md`.
- Do not weaken lock, override, or tamper behavior. See `postmortem/`.
- gstack is vendored at `./gstack`. Cursor wrappers are in `.cursor/skills/`. Read `gstack/<skill>/SKILL.md` when a slash command is invoked.

## Verifying the lock

Check claims about lock state against the enforcer. Exercise the affected transitions in an
isolated test, including a closed window and a rejected override when relevant. If a
platform test is unavailable, run the independent core checks and name the behavior still
unverified. Never use a live commitment as a test fixture.
