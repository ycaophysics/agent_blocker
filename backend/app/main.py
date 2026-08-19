from contextlib import asynccontextmanager
from datetime import datetime, timezone
from hmac import compare_digest

from fastapi import Depends, FastAPI, Header, HTTPException, Request
from pydantic import BaseModel, Field

from . import db, parser, phones, signing
from .config import settings
from .messaging import get_provider


@asynccontextmanager
async def lifespan(_app: FastAPI):
    errors = settings.configuration_errors()
    if errors:
        raise RuntimeError(
            "You Shall Not Code backend refuses to start:\n  - " + "\n  - ".join(errors)
        )
    yield


app = FastAPI(title="You Shall Not Code", version="0.2.0", lifespan=lifespan)


def require_configured() -> None:
    """Second line of defence if the process was started without the lifespan."""
    errors = settings.configuration_errors()
    if errors:
        raise HTTPException(status_code=503, detail="; ".join(errors))


def require_client_token(
    authorization: str | None = Header(default=None),
    x_client_token: str | None = Header(default=None, alias="x-client-token"),
) -> None:
    require_configured()
    provided = ""
    if authorization and authorization.lower().startswith("bearer "):
        provided = authorization[7:].strip()
    elif x_client_token:
        provided = x_client_token.strip()
    if not compare_digest(provided, settings.client_api_token.strip()):
        raise HTTPException(status_code=401, detail="Invalid client token")


class OverrideIn(BaseModel):
    commitment_id: str = Field(alias="commitmentId")
    task: str
    reason: str
    code: str
    display_name: str = Field(alias="displayName")
    contact_phone: str = Field(alias="contactPhone")
    member_phones: list[str] = Field(default_factory=list, alias="memberPhones")

    model_config = {"populate_by_name": True}


@app.get("/health")
def health() -> dict:
    configured = not settings.configuration_errors()
    return {"ok": configured, "app": "you-shall-not-code", "configured": configured}


def _same_contact(row, body: OverrideIn) -> bool:
    if not phones.same_phone(row["contact_phone"], body.contact_phone):
        return False
    existing = {phones.digits(n) for n in db.decode_members(row["member_phones"])}
    incoming = {phones.digits(n) for n in body.member_phones if n.strip()}
    return existing == incoming


@app.post("/overrides", dependencies=[Depends(require_client_token)])
def register_override(body: OverrideIn) -> dict:
    if not body.contact_phone.strip():
        raise HTTPException(status_code=400, detail="contactPhone is required")
    if not body.code.strip():
        raise HTTPException(status_code=400, detail="code is required")
    conn = db.connect()
    existing = conn.execute(
        "SELECT * FROM overrides WHERE commitment_id = ?", (body.commitment_id,)
    ).fetchone()
    if existing is not None and not _same_contact(existing, body):
        # Re-pointing an existing request at a different approver is what a local
        # bypass would look like. The first registration owns the approver.
        db.log_decision(
            conn,
            body.commitment_id,
            body.contact_phone,
            "REJECTED",
            "attempted to re-target an existing override at a different contact",
        )
        conn.close()
        raise HTTPException(
            status_code=409,
            detail="This override is already registered to a different accountability contact.",
        )

    now = datetime.now(timezone.utc).isoformat()
    code = body.code.strip().upper()
    if existing is not None and existing["code"] == code:
        # Idempotent retry of a registration the client could not confirm. Never
        # discards a decision that has already been made.
        conn.close()
        return {"ok": True, "status": existing["status"], "duplicate": True}

    conn.execute(
        """
        INSERT INTO overrides(
            commitment_id, task, reason, code, display_name, contact_phone,
            member_phones, status, approver, decided_at, signature, created_at
        ) VALUES (?, ?, ?, ?, ?, ?, ?, 'OVERRIDE_REQUESTED', NULL, NULL, NULL, ?)
        ON CONFLICT(commitment_id) DO UPDATE SET
            task=excluded.task,
            reason=excluded.reason,
            code=excluded.code,
            display_name=excluded.display_name,
            contact_phone=excluded.contact_phone,
            member_phones=excluded.member_phones,
            status='OVERRIDE_REQUESTED',
            approver=NULL,
            decided_at=NULL,
            signature=NULL
        """,
        (
            body.commitment_id,
            body.task,
            body.reason,
            code,
            body.display_name,
            body.contact_phone.strip(),
            db.encode_members(body.member_phones),
            now,
        ),
    )
    conn.commit()
    db.log_decision(conn, body.commitment_id, body.contact_phone, "REGISTERED", "")
    conn.close()
    return {"ok": True, "status": "OVERRIDE_REQUESTED"}


@app.get("/overrides/{commitment_id}", dependencies=[Depends(require_client_token)])
def get_override(commitment_id: str) -> dict:
    conn = db.connect()
    row = conn.execute(
        "SELECT * FROM overrides WHERE commitment_id = ?", (commitment_id,)
    ).fetchone()
    conn.close()
    if not row:
        raise HTTPException(status_code=404, detail="Override request not found")
    return {
        "commitmentId": row["commitment_id"],
        "status": row["status"],
        "approver": row["approver"],
        "decidedAt": row["decided_at"],
        "signature": row["signature"],
        "task": row["task"],
    }


@app.get("/signing-check", dependencies=[Depends(require_client_token)])
def signing_check(nonce: str) -> dict:
    """Proves this backend holds the same signing secret as the desktop client.

    Pasting a mismatched OVERRIDE_SIGNING_SECRET otherwise fails silently: every
    approval would arrive with a signature the client rejects, and the user would
    only find out while locked out and waiting.
    """
    if not nonce or len(nonce) < 8:
        raise HTTPException(status_code=400, detail="nonce must be at least 8 characters")
    return {"signature": signing.sign(settings.override_signing_secret.strip(), nonce)}


@app.post("/webhooks/sendblue")
async def sendblue_webhook(
    request: Request,
    sb_signing_secret: str | None = Header(default=None, alias="sb-signing-secret"),
    x_webhook_secret: str | None = Header(default=None, alias="x-webhook-secret"),
) -> dict:
    require_configured()
    provided = sb_signing_secret or x_webhook_secret or ""
    if not compare_digest(provided, settings.sendblue_webhook_secret.strip()):
        raise HTTPException(status_code=401, detail="Invalid webhook secret")

    payload = await request.json()
    if payload.get("is_outbound"):
        return {"ok": True, "ignored": "outbound"}

    handle = payload.get("message_handle") or ""
    from_number = payload.get("from_number") or payload.get("number") or ""
    content = payload.get("content") or ""
    conn = db.connect()
    if handle:
        existing = conn.execute(
            "SELECT message_handle FROM inbound WHERE message_handle = ?", (handle,)
        ).fetchone()
        if existing:
            conn.close()
            return {"ok": True, "duplicate": True}
        conn.execute(
            "INSERT INTO inbound(message_handle, from_number, content, created_at)"
            " VALUES (?, ?, ?, ?)",
            (handle, from_number, content, datetime.now(timezone.utc).isoformat()),
        )
        conn.commit()

    parsed = parser.parse_decision(content)
    if not parsed:
        conn.close()
        return {"ok": True, "ignored": "not a decision"}

    if not phones.digits(from_number):
        db.log_decision(conn, None, from_number, "REJECTED", "no sender number")
        conn.close()
        return {"ok": True, "ignored": "unknown sender"}

    # Only the requests this sender was actually asked to decide are in scope.
    pending = conn.execute(
        "SELECT * FROM overrides WHERE status = 'OVERRIDE_REQUESTED' ORDER BY created_at DESC"
    ).fetchall()
    mine = [
        row
        for row in pending
        if phones.any_phone_matches(from_number, db.authorized_numbers(row))
    ]

    if parsed.code:
        code = parsed.code.upper()
        row = next((candidate for candidate in mine if candidate["code"] == code), None)
        if row is None:
            # Either that code belongs to somebody else's request, or it is wrong.
            # Both are refusals. Never fall back to "their most recent request".
            db.log_decision(
                conn,
                None,
                from_number,
                "REJECTED",
                f"code {code} is not pending for this sender",
            )
            conn.close()
            return {"ok": True, "ignored": "code does not match a pending request from you"}
    elif len(mine) == 1:
        row = mine[0]
    else:
        detail = "no pending request" if not mine else "multiple pending requests, code required"
        db.log_decision(conn, None, from_number, "REJECTED", detail)
        conn.close()
        return {"ok": True, "ignored": detail}

    decided_at = datetime.now(timezone.utc).isoformat()
    approved = parsed.approved
    status = "OVERRIDE_APPROVED" if approved else "OVERRIDE_DENIED"
    signature = signing.sign(
        settings.override_signing_secret.strip(),
        signing.decision_payload(row["commitment_id"], approved, from_number, decided_at),
    )
    updated = conn.execute(
        """
        UPDATE overrides
        SET status = ?, approver = ?, decided_at = ?, signature = ?
        WHERE commitment_id = ? AND status = 'OVERRIDE_REQUESTED'
        """,
        (status, from_number, decided_at, signature, row["commitment_id"]),
    ).rowcount
    conn.commit()
    if not updated:
        conn.close()
        return {"ok": True, "ignored": "already decided"}
    db.log_decision(conn, row["commitment_id"], from_number, status, "")
    conn.close()

    try:
        provider = get_provider()
        verb = "APPROVED" if approved else "DENIED"
        provider.send_text(
            from_number,
            "Override {verb} for {name}.\n\nCommitment:\n“{task}”\n"
            "This message was automatically generated by Commitment Gate.".format(
                verb=verb, name=row["display_name"], task=row["task"]
            ),
        )
    except Exception:  # noqa: BLE001 - the confirmation text is best effort
        pass
    return {"ok": True, "status": status}


# Intentionally no local approve endpoint.
