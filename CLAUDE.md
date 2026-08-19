# You Shall Not Code

Desktop commitment gate. Coding agents stay locked until the user completes a self-authored task or an accountability contact approves an override. There is no local skip.

Read `postmortem/` before related changes so those failures are not reintroduced.

## gstack

This repo vendors [gstack](https://github.com/garrytan/gstack) at `./gstack` (git submodule).

Load skills from `gstack/<skill-name>/SKILL.md`. In Cursor, project skills live under `.cursor/skills/` and point at those files.

Use `/browse` from gstack for dedicated gstack browser work. Available skills include `/office-hours`, `/plan-ceo-review`, `/plan-eng-review`, `/plan-design-review`, `/design-consultation`, `/design-shotgun`, `/design-html`, `/review`, `/ship`, `/land-and-deploy`, `/canary`, `/benchmark`, `/browse`, `/connect-chrome`, `/qa`, `/qa-only`, `/design-review`, `/setup-browser-cookies`, `/setup-deploy`, `/setup-gbrain`, `/retro`, `/investigate`, `/document-release`, `/document-generate`, `/codex`, `/cso`, `/autoplan`, `/plan-devex-review`, `/devex-review`, `/careful`, `/freeze`, `/guard`, `/unfreeze`, `/gstack-upgrade`, `/learn`.

After cloning, initialize the submodule:

```bash
git submodule update --init --depth 1 gstack
```

## Skill routing

- End-user UI → `/plan-design-review` (plan) or `/design-review` (live)
- Onboarding / docs / DX → `/plan-devex-review` or `/devex-review`
- Architecture / tests → `/plan-eng-review` or `/review`
- Product framing → `/office-hours` then `/plan-ceo-review`
