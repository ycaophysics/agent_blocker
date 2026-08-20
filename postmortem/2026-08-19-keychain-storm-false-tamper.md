# 2026-08-19 — A keychain prompt storm minted a second integrity key and locked a user out

A first-run install with **zero commitments** ended up fully locked, killing
Claude Code and the Codex CLI on sight, with a tamper record the user could not
have caused.

## What happened

1. Every Tauri command opens a `Store`, and `Store::open` reads the integrity key
   from the login keychain. `app_settings` probes five more secrets. The UI polls
   three commands every four seconds; the enforcer polls the backend token every
   three. Neither binary carries a developer signature, so macOS re-authorized
   almost every one of those reads: a password dialog every few seconds from two
   processes at once.
2. One of those reads did not come back with the secret — a denied prompt is
   enough. `get_secret` treated *any* keychain error as "not stored" and fell
   through to the plaintext fallback file, which did not exist either.
3. `load_or_create_integrity_key` therefore did what it was written to do on a
   first run: it generated a **new** random key and stored it, landing in
   `~/Library/Application Support/YouShallNotCode/.integrity-key` (19:47 local)
   while the original key sat untouched in the keychain (created 17:51).
4. `lock.json` had been signed with the original key, so its HMAC no longer
   verified. That is indistinguishable, to the code, from someone editing the
   lock file: tamper recorded, reason "The lock file was edited or replaced."
5. Tamper means fail closed. With no commitment to complete, there was nothing
   the user could finish to get unlocked, and the enforcer kept killing every
   protected tool — `blocked_launch ... killed=true` for Claude Code and the
   Codex CLI, on repeat.

## Root cause

Two independent decisions that are each defensible alone:

- **Unreadable was conflated with absent.** A keychain that refuses to hand over
  a secret is not a keychain without that secret. The first means stop; only the
  second means create.
- **Nothing cached.** Reading a secret per command turned a rare dialog into a
  constant one, which is what made a denial likely in the first place.

Fail-closed then converted a self-inflicted key rotation into an unrecoverable
lockout, because the recovery path (finish your commitment) does not exist when
there is no commitment.

## The fix

- `credentials::read_secret` matches on the error: `NoEntry` falls through to the
  fallback file, every other error propagates. An unreadable keychain can no
  longer reach the key-creation path.
- Secrets are cached per process, keyed by data directory, invalidated through a
  `.secrets-revision` file the writer bumps — so the other process notices a
  rewrite without asking the keychain whether anything changed.
- `install_login_item` only rewrites the plist and bounces launchd when the file
  actually changed or the job is not registered. It ran on every enforcer start,
  and each unload killed the process doing the installing.

## Prevention checklist

- [ ] No keychain read on a polled path. If the UI or the enforcer polls it, the
      value is cached or lives in SQLite.
- [ ] Any code that can *create* a key or secret proves the store is empty first;
      an error is never evidence of absence.
- [ ] A fail-closed state must have a reachable exit. Tamper with no commitment
      needs the honor-mode clear path to be obvious in the UI.
- [ ] After changing anything under `credentials.rs`, check for a stray
      `.integrity-key` in the data directory — it means a rotation happened.
