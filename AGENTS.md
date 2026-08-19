# Agent notes

This is **You Shall Not Code**, a Tauri desktop commitment gate. Closing the window does not unlock tools; a background enforcer does.

- Product UI is in `desktop/`. Use shadcn/ui components under `desktop/src/components/ui/`. Follow `DESIGN.md`.
- Do not weaken lock, override, or tamper behavior. See `postmortem/`.
- gstack is vendored at `./gstack`. Cursor wrappers are in `.cursor/skills/`. Read `gstack/<skill>/SKILL.md` when a slash command is invoked.
