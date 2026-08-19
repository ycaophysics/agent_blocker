# Setup without a terminal

If you chose **I can give up without a reply**, skip the website parts of this file. You still need Sendblue and a person, because finishing a task always texts them.

This file’s website steps are only for **they have to reply yes if I give up**: an app you install, plus a small yes/no website you host once.

The website is separate on purpose. Whoever controls it can sign override
approvals, so running it on the machine you are trying to lock means you can
approve your own excuses. Hosting it elsewhere is what makes that mode true
rather than aspirational.

---

## Part 1 — Host the approval service (once, ~5 minutes)

You need the repo on GitHub first. Both hosts below deploy straight from it.

### Generate your secrets

Three random values. Any password generator works, or open
<https://www.random.org/strings/> and make three 40-character strings. Keep them
somewhere you can copy from — you paste two of them into the app later.

| Name | Used for |
|---|---|
| `OVERRIDE_SIGNING_SECRET` | The service signs approvals with it; the app checks them |
| `CLIENT_API_TOKEN` | Lets your app talk to the service |
| `SENDBLUE_WEBHOOK_SECRET` | Lets Sendblue talk to the service, and nobody else |

### Option A — Railway (easiest)

1. Go to <https://railway.app> → **New Project** → **Deploy from GitHub repo**
2. Pick this repository
3. **Settings → Root Directory** → set to `backend`
4. **Variables** → add:
   ```
   OVERRIDE_SIGNING_SECRET   = <your first secret>
   CLIENT_API_TOKEN          = <your second secret>
   SENDBLUE_WEBHOOK_SECRET   = <your third secret>
   SENDBLUE_API_KEY_ID       = <from Sendblue>
   SENDBLUE_API_SECRET       = <from Sendblue>
   SENDBLUE_FROM_NUMBER      = +1...
   ```
5. **Settings → Networking → Generate Domain**
6. Open `https://<your-domain>/health` — it must say `"configured": true`

If it says `configured: false`, a secret is missing or too short. The service
refuses to work rather than accepting approvals it cannot authenticate.

### Option B — Fly.io

`backend/fly.toml` is ready. From the Fly dashboard, or once with the CLI:

```bash
cd backend
fly launch --no-deploy
fly secrets set OVERRIDE_SIGNING_SECRET=... CLIENT_API_TOKEN=... SENDBLUE_WEBHOOK_SECRET=... \
  SENDBLUE_API_KEY_ID=... SENDBLUE_API_SECRET=... SENDBLUE_FROM_NUMBER=+1...
fly volumes create ysnc_data --size 1
fly deploy
```

The machine sleeps when idle and wakes when Sendblue delivers a reply.

### Point Sendblue at it

In the Sendblue dashboard, set the inbound/receive webhook to:

```
https://<your-domain>/webhooks/sendblue
```

and set its signing secret to your `SENDBLUE_WEBHOOK_SECRET`. Replies without
that header are rejected — otherwise anyone who found the URL could approve your
overrides.

---

## Part 2 — Install the app

### Get the installers

Push a tag and GitHub builds both. From GitHub Desktop:

1. **Repository → Push** (make sure your work is pushed)
2. **History** → right-click the top commit → **Create tag** → `v0.1.1`
3. **Push** again to send the tag

The **Actions** tab builds the Windows `.msi` and the macOS `.dmg`, then attaches
them to a draft release under **Releases**. Publish the draft, or download the
files straight from the Actions run.

To build without tagging: **Actions → Release → Run workflow**, then download the
artifacts when it finishes.

### Install

**Windows** — run the `.msi`. SmartScreen will warn because the app is not code
signed: **More info → Run anyway**.

**macOS** — open the `.dmg`, drag the app to Applications. Gatekeeper blocks
unsigned apps on first launch: **right-click the app → Open → Open**. Double
clicking will not work the first time.

Signing removes both warnings and needs a paid developer account
(Apple $99/yr, a Windows certificate is a few hundred). Not required for personal
use.

---

## Part 3 — Fill in Setup

Open the app. Pick **They have to reply yes if I give up**, then fill in:

| Step | Value |
|---|---|
| Your name | Appears in the texts |
| Yes/no website address | `https://<your-domain>` from Part 1 |
| Approval password | Same as `OVERRIDE_SIGNING_SECRET` |
| App password | Same as `CLIENT_API_TOKEN` |
| Sendblue API key id / secret | From Sendblue |
| Sendblue from-number | E.164, e.g. `+15551234567` |
| Your person | Someone who can reply APPROVE / DENY |
| Background lock | Install login persistence |

Each secret field has a **Where do I get this?** expander. After first run, **Settings** holds the same values in tabs.

Click **Save and test connection** on the approval-service step. It checks the URL, that the service is configured, that the token is accepted, and that the signing secret matches — that last one otherwise fails silently and you would only find out while locked out, waiting for an approval the app then rejects.

---

## Part 4 — First test, safely

The app kills coding agents. Before pointing it at real ones, test with something
harmless:

1. **Settings → Tools** → add `Test` / `notepad.exe` (Windows) or
   `TextEdit` (macOS)
2. **New Commitment** → *Test the lock* → pick your contact → Create
3. Open Notepad. It closes within a second and you get a **CODING LOCKED**
   notification.
4. Press **I COMPLETED IT** → your contact gets a text → unlocked

Now it is safe to rely on it for real work.

---

## What costs money

- Railway and Fly both have free or near-free tiers for something this small
- Sendblue is paid per account/message — the only unavoidable cost
- GitHub Actions is free for public repos, and has a monthly free allowance for
  private ones (a macOS build minute counts as ten, so tag deliberately)
