# You Shall Not Code

A desktop commitment gate. Coding agents stay locked until you either:

1. Do the hard task and publicly declare it over Sendblue, or
2. Admit you did not do it and ask another human for an override.

There is no Skip, Snooze, Cancel, or local Disable.

The app never invents tasks. You create them.

## Architecture

```
Desktop UI (Tauri + React)
        ↓
Local enforcement service (Rust)
        ↓
Commitment state (SQLite + HMAC lockfile)

FastAPI backend: override authorization + Sendblue inbound webhooks
```

Closing the GUI does not unlock tools. The background enforcer keeps watching processes.

## Install it without a terminal

If you just want to use the app rather than develop it, see
**[docs/DEPLOY.md](docs/DEPLOY.md)**: host the approval service once from a web
dashboard, tag a release so GitHub builds the Windows and macOS installers, and
enter everything else in Settings.

The rest of this file is for working on the code.

## Prerequisites

- Rust (stable)
- Node.js 20+
- Python 3.11+
- A [Sendblue](https://sendblue.co) account (iMessage / SMS)

## Run locally (Windows)

From the repo root:

```powershell
python scripts/make_icons.py
cargo build -p ysnc-enforcer
cd backend
python -m venv .venv
.\.venv\Scripts\activate
pip install -r requirements.txt
copy .env.example .env
python ..\scripts\gen_secrets.py   # paste the three secrets into .env
# then add your Sendblue key id, secret and from-number
uvicorn app.main:app --app-dir . --host 127.0.0.1 --port 8787
```

The backend refuses to start until `OVERRIDE_SIGNING_SECRET`, `SENDBLUE_WEBHOOK_SECRET` and
`CLIENT_API_TOKEN` are set to real values. An unauthenticated webhook would let anyone approve
an override, so there is no permissive default.

In a second terminal:

```powershell
cd desktop
npm install
npm run tauri dev
```

The desktop app will try to spawn `ysnc-enforcer`. In Settings, click **Install login persistence** so the lock survives reboot.

## Run locally (macOS)

Same steps, with:

```bash
python3 -m venv .venv
source .venv/bin/activate
cp .env.example .env
uvicorn app.main:app --host 127.0.0.1 --port 8787
```

The enforcer installs a LaunchAgent at `~/Library/LaunchAgents/com.youshallnotcode.enforcer.plist`.

## First-run setup

In **Settings**:

1. Your name (used in accountability messages)
2. Sendblue API key id, secret, and from-number (E.164)
3. Override signing secret — must match `OVERRIDE_SIGNING_SECRET` in `backend/.env`
4. Backend client token — must match `CLIENT_API_TOKEN` in `backend/.env`
5. Add an accountability contact with their phone number
6. Install the background enforcer

Credentials go to the OS keychain (Windows Credential Manager / macOS Keychain). Where no keychain
is available, or when `YSNC_DATA_DIR` is set for a self-contained install, they are files in the app
data folder instead — owner-only on macOS and Linux. Settings states which of the two is in use
rather than claiming the keychain unconditionally. Nothing is hard-coded.

## MVP test

1. Create a commitment: *Send 5 cold emails before coding*
2. Coding agents (Codex, Claude Code, Cursor, Windsurf, Gemini CLI, Aider, plus any custom executable) are blocked
3. Try launching one → notification: **CODING LOCKED / Complete first: …**
4. Do the task outside the app
5. Press **I completed it**
6. Sendblue sends the completion message
7. On Sendblue success, tools unlock immediately

Override path:

1. Press **Request override** and give a reason
2. Accountability person receives the request and replies `APPROVE ABC123` or `DENY ABC123`
3. Tools stay locked until the backend records a signed approval
4. The local app cannot approve an override

For a safe first block test, add `notepad.exe` (Windows) or `TextEdit` (macOS) as a custom executable instead of locking Cursor while you are still developing this repo.

## Override webhook

The backend must be reachable by Sendblue:

```
POST /webhooks/sendblue
```

Point a public HTTPS URL (Cloudflare Tunnel, ngrok, or a deployed host) at that path, then configure it as a Sendblue `receive` webhook with `SENDBLUE_WEBHOOK_SECRET`.

An inbound reply is accepted only when **both** hold:

- the sender is one of the numbers the request was actually sent to, and
- the reply quotes the code for one of *that sender's* pending requests.

A wrong code is a refusal, never a fallback to the sender's most recent request. Registering an
override for a commitment that already has one is rejected if it names a different contact, so a
pending request cannot be re-pointed at a friendlier approver.

The desktop enforcer polls `GET /overrides/{id}` (bearer token) and unlocks only when the HMAC
signature verifies **and** the approver is one of that commitment's contact numbers. There is no
local approve API.

If the backend was unreachable when the request was made, the enforcer notices the missing
registration on its next poll and re-registers it; Today shows a warning until it lands.

## Tamper handling

The lock does not live in the database alone. A signed `lock.json` records which database it
belongs to and which commitments were holding the lock, so:

- deleting or replacing `ysnc.db` is detected instead of unlocking,
- deleting a locked row is detected,
- editing any commitment field (including evidence, delivery status and override metadata) breaks
  its signature,
- an unreadable `lock.json` counts as locked.

A detected tamper writes `tamper.json` and keeps everything locked across restarts. Clearing it
needs the same external approval as any override — Today shows a panel to ask a contact — and your
accountability contact is texted once when it happens.

Wiping the whole app data folder is uninstall, and uninstall stays easy on purpose.

## Tests

```bash
cd desktop && npm run sidecar            # stage the enforcer; the desktop crate needs it
cd .. && cargo test --workspace --all-targets   # core, enforcer, packaging guards
cd backend && pip install -r requirements-dev.txt && python -m pytest -q
cd ../desktop && npx tsc --noEmit
```

`npm run sidecar` builds `ysnc-enforcer` and stages it where Tauri expects it.
`npm run tauri build` runs it automatically; a bare `cargo build` of the desktop
crate does not, and fails until it has been run once.

## Uninstall

This is not malware-style persistence.

- **Remove login item** in Settings (only while unlocked)
- Delete the app
- Windows: `HKCU\Software\Microsoft\Windows\CurrentVersion\Run\YouShallNotCodeEnforcer`
- macOS: unload and delete `~/Library/LaunchAgents/com.youshallnotcode.enforcer.plist`

## Messaging

Sendblue only. The provider is behind a small `MessagingProvider` trait / protocol so another vendor could be added later. Twilio is not integrated.

## Product rule

Do the hard task and publicly declare it, or admit failure and ask another human.

Quietly escaping into coding tools is the option this app removes.
