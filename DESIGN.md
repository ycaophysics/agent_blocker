# Design system — You Shall Not Code

App UI. A desktop lock, not a dashboard and not a landing page.

## Product

The window answers one question: **are coding agents allowed to run?** Everything else exists to make that answer honest and to get a first-time user to a working lock without leaving the app.

## Personality

Solemn, calm, specific. An oath, not a productivity SaaS. No celebration, no "unlock your potential," no feature grids.

## Type

- **UI:** IBM Plex Sans
- **Status, codes, process names, secrets:** IBM Plex Mono
- Two families only. Never Inter, Roboto, system-ui as the primary face.

## Color

Warm stone dark. One accent.

| Token | Role |
|---|---|
| Background | Warm near-black, not cool zinc |
| Foreground | Parchment, not pure white |
| Primary | Parchment inverted buttons |
| Locked | Oxblood |
| Unlocked | Sage |
| Destructive | Same oxblood family as locked |
| Muted | Warm taupe |

No purple, no gradient mesh, no colored icon circles.

## Layout

- One visual anchor on Today: LOCKED / UNLOCKED
- Persistent chrome: wordmark, section nav with current page marked, lock pill
- Cards only when the card *is* the interaction (an active commitment, a setup step)
- Settings after first run: tabs, not one scrolling form
- First run: choose how you unlock, then only the steps that mode needs. Do not dump every secret field at once.

## Density

Comfortable (`gap-6` / `p-6` / `text-sm` body). Touch/click targets at least 36px in this desktop window; 44px for primary actions.

## Copy

Utility language. Orientation, status, action.

- Buttons name the outcome: "Save Sendblue keys", "Install background lock", "I completed it"
- Empty states include the next action
- Errors say what failed and what to do
- No happy talk. No instructions longer than one sentence unless the field is a secret the user must fetch from elsewhere — then one short "where" expander, not a tutorial.

## Motion

Almost none. Focus rings and hover on controls. Respect `prefers-reduced-motion`.

## First-run success

The user can answer, without reading a README:

1. What this app does
2. That finishing always texts someone
3. Whether giving up needs their reply
4. What they still need to fill in
5. Which step they are on
6. What happens when they press the primary button
