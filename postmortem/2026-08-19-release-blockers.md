# 2026-08-19 — Release blockers found in the first full review

Six defects in 0.1 meant the app could look like it was enforcing a commitment
while it was not, or could be talked out of one by the wrong person. All six are
fixed; this records how they happened so they are not reintroduced.

## 1. The installer shipped the GUI without the enforcer

**What happened.** `tauri build` produced MSI and NSIS installers containing only
`desktop.exe`. On a clean machine the UI would show **LOCKED** while every coding
agent kept running. Automatic enforcer startup errors were discarded with
`let _ = spawn_enforcer()`, so nothing said otherwise.

**Root cause.** The enforcer was a separate workspace binary that only ever
existed in the developer's `target/` directory. Tauri bundles nothing it is not
told about, and `bundle.externalBin` was empty. Two independent build steps, one
of which was never wired into the release path.

**The fix.** `bundle.externalBin` declares `binaries/ysnc-enforcer`;
`desktop/scripts/build-sidecar.mjs` builds the enforcer and stages it under the
target-triple name Tauri requires; `npm run build` (the `beforeBuildCommand`)
calls it, so the app cannot be packaged without it. `spawn_enforcer` failures now
reach the UI as `TodaySnapshot.enforcerError`.

**Prevention checklist**

- [ ] `npm run sidecar` then `cargo test -p desktop --test packaging` (the
      packaging test compiles the desktop crate, and tauri-build errors if the
      sidecar file is not already staged — see
      `2026-08-19-macos-installer-missing-sidecar.md`).
- [ ] After any `tauri.conf.json` or build-script change, run `npm run tauri build`
      and confirm both `desktop.exe` and `ysnc-enforcer.exe` are in the bundle
      (`msiexec /a <msi> /qn TARGETDIR=<dir>` and list the `.exe` files).
- [ ] Never swallow a `spawn_enforcer` error. If the enforcer cannot run, the UI
      says so.

## 2. Anyone could approve an override

**What happened.** Two reproducible bypasses: an unrelated number could approve a
request by quoting a known code, and the configured contact could approve with
the *wrong* code. Webhook verification was off unless a secret was configured,
and the repo shipped a working default signing secret.

**Root cause.** The webhook matched on code *or*, failing that, fell back to "the
sender's most recent pending request". Neither branch ever asked whether the
sender was the person the request was sent to. Optional security defaults meant
the insecure path was the default path.

**The fix.** A reply is accepted only when the sender is one of the numbers the
request was actually sent to *and* the quoted code belongs to one of that
sender's pending requests. A wrong code is a refusal, never a fallback. Bare
`YES`/`NO` resolves only when the sender has exactly one pending request. The
backend refuses to start unless `OVERRIDE_SIGNING_SECRET`,
`SENDBLUE_WEBHOOK_SECRET` and `CLIENT_API_TOKEN` are set to real values, and both
override endpoints require the client token. Re-registering an existing request
with a different contact is rejected, so a pending request cannot be re-pointed
at a friendlier approver. The desktop independently checks that the approver is
one of the commitment's contact numbers before unlocking.

**Prevention checklist**

- [ ] Any new decision path answers both questions: *who sent this* and *which
      request is it for*. One without the other is not authorization.
- [ ] No security control is optional-by-default. If a secret is missing, refuse
      to start.
- [ ] `cd backend && python -m pytest -q` — the stranger and wrong-code cases are
      regression tests.
- [ ] `cargo test -p ysnc-core --test override_roundtrip` exercises the whole
      chain against the live backend.

## 3. Deleting the database unlocked everything

**What happened.** Integrity verification only checked rows that still existed.
An empty replacement database had nothing to fail, so the next snapshot was
simply "unlocked".

**Root cause.** The lock was derived entirely from the thing being protected.
Absence of evidence was read as evidence of absence.

**The fix.** The signed lock file records the database's `install_id` and the ids
that were holding the lock. A different install id, a missing locked row, an
unreadable lock file, or a row whose signature no longer matches all produce a
tamper state, which writes a `tamper.json` sentinel that survives restarts and
keeps the lock on. Clearing it requires an externally approved override — there
is no local button. The commitment signature now covers every field, evidence and
override metadata included.

**Prevention checklist**

- [ ] Every new "is it locked?" input fails closed when it is missing or
      unreadable, not open.
- [ ] `cargo test -p ysnc-core db::tests` covers delete-database, delete-row and
      edit-row.
- [ ] Changing the signed payload needs a compatibility path: the previous format
      still verifies and rows are re-signed on upgrade (see
      `integrity::commitment_payload_v1`). Otherwise every existing user is told
      they tampered.
- [ ] Files written by both processes use `paths::write_atomic`, whose temporary
      name includes the pid.

## 4. Deleting a contact stranded the commitment that needed them

**What happened.** Contact removal was immediate and unguarded. Messaging
resolves the contact at send time, so completion and override both then failed
with "Accountability contact not found" — locked with no way out.

**Root cause.** A foreign-key relationship maintained by nothing.

**The fix.** `delete_contact` refuses while any open commitment or live recurring
rule names the contact, and lists them. Settings checks first and explains.

**Prevention checklist**

- [ ] Before deleting anything referenced elsewhere, ask what still points at it.
- [ ] Deletions that can strand a lock are guarded in the core, not only in the UI.

## 5. A failed backend registration was never retried

**What happened.** `request_override` recorded the request, texted the contact,
then tried to register it with the backend. A failure there was logged and
dropped. Polling was GET-only, so the missing POST was never repaired: the
contact could reply all they liked and nothing would unlock.

**Root cause.** A comment claiming "polling can still resolve it" that the code
did not implement.

**The fix.** Registration happens before the text and retries three times; a
failure marks the request pending and returns an honest message. Polling treats a
404 as "never registered" and re-registers. Today shows a warning while any
request is unregistered.

**Prevention checklist**

- [ ] A step that can fail silently either retries or surfaces. Never both
      neither.
- [ ] Do not describe recovery behaviour in a comment without a test:
      `a_registration_lost_to_an_outage_is_retried_by_polling`.

## 6. Smaller defects fixed in the same pass

- Recurring activation was check-then-insert; a unique index on
  `(template_id, period_key)` now makes duplicate periods impossible and the
  loser of the race backs off.
- Today and Settings showed a permanent `Loading…` when the first command
  failed; both now show the error and a retry.
- Group sends had no per-recipient record, so a retry after a partial failure
  texted people twice; a `message_deliveries` ledger makes sends idempotent.
- Self-exemption trusted process *names*, so renaming a coding agent to
  `desktop.exe` bought immunity; it now compares executable paths.
- The Windows Run registry value was unquoted and broke on paths with spaces.
- Settings claimed credentials were always in the OS keychain; it now reports
  where they actually are.

## Standing checks before shipping a build

```bash
cd desktop && npm run sidecar && cd ..
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace --all-targets
cd backend && python -m pytest -q
cd desktop && npx tsc --noEmit && npm run tauri build
```
