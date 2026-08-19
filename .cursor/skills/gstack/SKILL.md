---
name: gstack
description: Garry Tan's gstack skill pack, vendored in this repo at ./gstack. Use when the user invokes a gstack slash command or asks for office-hours, design-review, review, QA, ship, or related workflows.
---

# gstack (vendored)

This repository includes [gstack](https://github.com/garrytan/gstack) as a git submodule at `gstack/`.

When the user runs a gstack command (`/design-review`, `/review`, `/office-hours`, `/qa`, `/ship`, and the rest), **read and follow** `gstack/<skill-name>/SKILL.md` in this repo. Treat that file as executable instructions.

## Common skills

| Command | Skill file |
|---|---|
| `/design-review` | `gstack/design-review/SKILL.md` |
| `/plan-design-review` | `gstack/plan-design-review/SKILL.md` |
| `/review` | `gstack/review/SKILL.md` |
| `/office-hours` | `gstack/office-hours/SKILL.md` |
| `/qa` | `gstack/qa/SKILL.md` |
| `/ship` | `gstack/ship/SKILL.md` |
| `/investigate` | `gstack/investigate/SKILL.md` |
| `/cso` | `gstack/cso/SKILL.md` |
| `/autoplan` | `gstack/autoplan/SKILL.md` |
| `/devex-review` | `gstack/devex-review/SKILL.md` |

If the submodule is missing, run `git submodule update --init --depth 1 gstack`.
