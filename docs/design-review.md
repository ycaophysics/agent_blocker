# Design audit — You Shall Not Code (before rebuild)

**Date:** 2026-08-19  
**Classifier:** App UI (desktop commitment gate)  
**Mode:** Full, source-rendered (Tauri invoke UI; no public URL)  
**Design Score: D**  
**AI Slop Score: B** — not generic SaaS purple; it is an unfinished oath, not a template.

## First impression

The app communicates **severity** — parchment on near-black, a 56px LOCKED — then immediately loses the user in a wall of unlabeled Settings fields.

I notice **there is no setup path**. First launch lands on Today. If nothing is configured, coding tools are UNLOCKED and the next obvious action is "New", which then says "add a contact in Settings first." Settings is eight password boxes with no order, no "where do I get this", no progress.

The first 3 things my eye goes to are: **the tiny tracked wordmark**, **four equal nav buttons**, **the giant LOCKED/UNLOCKED headline**. The nav does not tell me I am unfinished. The headline does not tell me *why* or *what to do*.

If I had to describe this in one word: **opaque**.

Page area test: header = identity+nav (clear). Gate = status (clear). Everything below Settings = unnamed sludge.

## Trunk test

| Question | Today | Settings | New |
|---|---|---|---|
| What site? | Partial (tiny wordmark) | Partial | Partial |
| What page? | FAIL (no page title) | PASS | PASS |
| Major sections? | PARTIAL (equal-weight buttons) | PARTIAL | PARTIAL |
| Options here? | FAIL if unconfigured | FAIL (too many) | FAIL (blocked by missing contact) |
| Where in the scheme? | FAIL | FAIL | FAIL |
| Search? | N/A | N/A | N/A |

**Today: FAIL. Settings: FAIL. New: PARTIAL.**

## Inferred design system (before)

- **Fonts:** Palatino / Times stack. Distinctive, but all UI chrome inherits serif including inputs and nav — hard to scan.
- **Colors:** Warm dark `#100e0c`, parchment `#f3ece1`, taupe, oxblood. Coherent. Keep the palette.
- **Heading scale:** 56px status + default h2. No steps in between.
- **Spacing:** Arbitrary 28/24/20/16/12. No 4/8 scale.
- **Radius:** None. Every surface is a sharp boxed border. Honest, but every box looks the same so hierarchy collapses.

## Findings

### FINDING-001 — First run has no wizard (high, content/hierarchy)

Settings dumps identity, backend URL, three vendor secrets, two HMAC secrets, contacts, process list, and login persistence in one scroll. Users cannot know order: Save → Test → Contact → Install lock.

**Fix:** Numbered setup wizard; Settings becomes tabs after setup. Incomplete setup is the default screen.

### FINDING-002 — Today does not say what to do when unconfigured (high, hierarchy)

UNLOCKED + "No active commitment" is the empty state. That is true and also the worst first-run message: the product looks idle, not uninstalled.

**Fix:** If setup is incomplete, a single banner: "This lock is not armed — 3 of 6 steps left" with a primary button to Setup.

### FINDING-003 — Nav fails the trunk test (high, wayfinding)

Four equal ghost buttons. Current page is inverted, but there is no page title on Today, no setup item, no lock pill in chrome.

**Fix:** Wordmark + lock pill + nav with current section + Setup badge when incomplete.

### FINDING-004 — Secrets have no "where" (high, content)

"Override signing secret" / "Backend client token" punish people who did not memorize `docs/DEPLOY.md`. Placeholder-as-hint is the only help.

**Fix:** Each secret field: visible label, short hint, expander "From the Railway/Fly variables you set when you hosted the approval service."

### FINDING-005 — Primary and secondary actions are the same component (medium, interaction)

Every button is a bordered serif rectangle. `primary` inverts fill. Destructive is a red border. Touch targets ~32px. No focus-visible ring.

**Fix:** shadcn Button variants; 36–44px; focus rings; "I completed it" vs "Request override" visually unequal.

### FINDING-006 — Empty and error states are one muted sentence (medium, interaction)

"No commitments yet." "Loading…" "Add an accountability contact in Settings first." No next action button except buried nav.

**Fix:** Empty states carry the next action. Loading uses skeletons that match layout.

### FINDING-007 — History is a stack of identical cards (medium, layout)

App UI hard rule: no dashboard-card mosaics. History should be a list/table with a status badge.

### FINDING-008 — window.confirm for delete (polish, interaction)

Replace with AlertDialog. Core still refuses deletion when a commitment points at the contact.

### FINDING-009 — Giant LOCKED competes with the task (medium, hierarchy)

56px status then a card with the actual work. Status should stay the anchor but the task and the two actions need equal scan weight once locked.

### FINDING-010 — Copy is a README pasted into the UI (medium, content)

Settings explains credential storage, webhook matching philosophy, and save-then-test in paragraphs. Users do not read it.

**Fix:** Cut to labels + one-line hints. Move the rest to the expander or docs.

## Category grades (before)

| Category | Grade | Why |
|---|---|---|
| Visual Hierarchy | D | Status shouts; setup is invisible |
| Typography | C | Distinctive serif, but chrome is unreadable |
| Spacing & Layout | D | One column of identical boxes |
| Color & Contrast | B | Warm coherent palette |
| Interaction States | D | No focus ring, tiny targets, confirm() |
| Responsive | C | Fixed 720 desktop window only |
| Content Quality | F | No setup path; instructions nobody reads |
| AI Slop | B | Not a template; underdesigned |
| Motion | C | None, which is fine |
| Performance Feel | B | Local Tauri |

## Goodwill (first-run flow)

```
Goodwill: 70
  Launch → Today UNLOCKED          70 → 55  (-15: product looks idle / unarmed)
  New → blocked, go to Settings    55 → 40  (-15: extra step, no path)
  Settings secret wall             40 → 20  (-20: format + mystery fields)
FINAL: 20/100  CRITICAL UX DEBT
```

## Quick wins

1. Setup wizard as default when incomplete
2. Setup badge + lock pill in chrome
3. Labels + "where this value comes from" on secrets
4. One primary action per view
5. Empty states with a button

---

## After rebuild (2026-08-19)

Rebuilt the desktop UI on shadcn/ui (Radix Nova, Tailwind v4) while keeping the warm stone / parchment / oxblood palette. First launch now opens **Setup**: five numbered steps with progress, “Where do I get this?” on secrets, and a **NOT ARMED** pill until the lock is actually configured.

**Design Score: B**  
**AI Slop Score: A** — IBM Plex, no purple, no feature grid, no icon circles.

| Category | Before | After |
|---|---|---|
| Visual Hierarchy | D | B |
| Typography | C | B |
| Spacing & Layout | D | B |
| Color & Contrast | B | B |
| Interaction States | D | B |
| Responsive | C | C (fixed desktop window) |
| Content Quality | F | B |
| AI Slop | B | A |
| Motion | C | B |
| Performance Feel | B | B |

Resolved: FINDING-001–010 as implemented. Remaining polish: live Tauri screenshots of the armed Today state; 44px primary targets (current lg is 36px); optional code-split of the Radix bundle.

Verify with `cd desktop && npx tsc --noEmit && npm run build:web`, then `npm run tauri dev` to walk Setup.

## Decision

Rebuild the desktop UI on shadcn/ui (New York, Radix, Tailwind) **keeping the warm stone/oxblood palette**. Do not replace the product with a generic zinc dashboard.
