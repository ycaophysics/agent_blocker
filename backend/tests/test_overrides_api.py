"""End-to-end tests for the override authorization rules.

The first two tests are the bypasses reported in the 2026-08-19 review:
an unrelated number approving with a known code, and the configured contact
approving with the wrong code.
"""

import importlib
import os

import pytest
from fastapi.testclient import TestClient

CONTACT = "+15555550123"
STRANGER = "+15555559999"
MEMBER = "+15555550777"

SIGNING = "s" * 48
WEBHOOK = "w" * 32
TOKEN = "t" * 32

AUTH = {"Authorization": f"Bearer {TOKEN}"}
HOOK = {"sb-signing-secret": WEBHOOK}


@pytest.fixture()
def client(tmp_path, monkeypatch):
    monkeypatch.setenv("YSNC_SERVER_DB", str(tmp_path / "server.db"))
    monkeypatch.setenv("OVERRIDE_SIGNING_SECRET", SIGNING)
    monkeypatch.setenv("SENDBLUE_WEBHOOK_SECRET", WEBHOOK)
    monkeypatch.setenv("CLIENT_API_TOKEN", TOKEN)
    from app import config

    importlib.reload(config)
    from app import main

    importlib.reload(main)
    with TestClient(main.app) as test_client:
        yield test_client


def register(client, commitment_id, code, contact=CONTACT, members=None, headers=AUTH):
    return client.post(
        "/overrides",
        headers=headers,
        json={
            "commitmentId": commitment_id,
            "task": "Send 5 cold emails",
            "reason": "Ran out of day",
            "code": code,
            "displayName": "Yuxuan",
            "contactPhone": contact,
            "memberPhones": members or [],
        },
    )


def inbound(client, from_number, content, handle="h1", headers=HOOK):
    return client.post(
        "/webhooks/sendblue",
        headers=headers,
        json={
            "message_handle": handle,
            "from_number": from_number,
            "content": content,
            "is_outbound": False,
        },
    )


def status_of(client, commitment_id):
    return client.get(f"/overrides/{commitment_id}", headers=AUTH).json()["status"]


def test_stranger_cannot_approve_with_a_known_code(client):
    register(client, "c1", "ABC123")
    body = inbound(client, STRANGER, "APPROVE ABC123").json()
    assert "status" not in body
    assert body["ignored"] == "code does not match a pending request from you"
    assert status_of(client, "c1") == "OVERRIDE_REQUESTED"


def test_contact_cannot_approve_with_the_wrong_code(client):
    register(client, "c1", "RIGHT1")
    body = inbound(client, CONTACT, "APPROVE WRONG1").json()
    assert "ignored" in body
    assert status_of(client, "c1") == "OVERRIDE_REQUESTED"


def test_contact_approves_with_the_right_code(client):
    register(client, "c1", "RIGHT1")
    body = inbound(client, CONTACT, "APPROVE RIGHT1").json()
    assert body["status"] == "OVERRIDE_APPROVED"
    row = client.get("/overrides/c1", headers=AUTH).json()
    assert row["approver"] == CONTACT
    assert row["signature"]


def test_group_member_may_approve(client):
    register(client, "c1", "RIGHT1", members=[MEMBER])
    assert inbound(client, MEMBER, "DENY RIGHT1").json()["status"] == "OVERRIDE_DENIED"


def test_formatting_differences_in_the_number_still_match(client):
    register(client, "c1", "RIGHT1")
    body = inbound(client, "+1 (555) 555-0123", "APPROVE RIGHT1").json()
    assert body["status"] == "OVERRIDE_APPROVED"


def test_bare_yes_needs_exactly_one_pending_request(client):
    register(client, "c1", "AAA111")
    register(client, "c2", "BBB222")
    body = inbound(client, CONTACT, "YES").json()
    assert body["ignored"] == "multiple pending requests, code required"
    assert status_of(client, "c1") == "OVERRIDE_REQUESTED"
    assert status_of(client, "c2") == "OVERRIDE_REQUESTED"


def test_bare_yes_resolves_a_single_pending_request(client):
    register(client, "c1", "AAA111")
    assert inbound(client, CONTACT, "YES").json()["status"] == "OVERRIDE_APPROVED"


def test_webhook_requires_the_signing_secret(client):
    register(client, "c1", "RIGHT1")
    response = inbound(client, CONTACT, "APPROVE RIGHT1", headers={})
    assert response.status_code == 401
    assert status_of(client, "c1") == "OVERRIDE_REQUESTED"


def test_registration_requires_the_client_token(client):
    assert register(client, "c1", "RIGHT1", headers={}).status_code == 401
    assert register(client, "c1", "RIGHT1", headers={"Authorization": "Bearer nope"}).status_code == 401


def test_reading_an_override_requires_the_client_token(client):
    register(client, "c1", "RIGHT1")
    assert client.get("/overrides/c1").status_code == 401


def test_override_cannot_be_retargeted_at_another_approver(client):
    register(client, "c1", "RIGHT1")
    response = register(client, "c1", "OTHER1", contact=STRANGER)
    assert response.status_code == 409
    assert inbound(client, STRANGER, "APPROVE OTHER1").json().get("status") is None
    assert status_of(client, "c1") == "OVERRIDE_REQUESTED"


def test_registration_retry_is_idempotent_and_keeps_a_decision(client):
    register(client, "c1", "RIGHT1")
    inbound(client, CONTACT, "APPROVE RIGHT1")
    again = register(client, "c1", "RIGHT1")
    assert again.json()["duplicate"] is True
    assert status_of(client, "c1") == "OVERRIDE_APPROVED"


def test_second_decision_does_not_overwrite_the_first(client):
    register(client, "c1", "RIGHT1", members=[MEMBER])
    assert inbound(client, CONTACT, "APPROVE RIGHT1", handle="h1").json()["status"] == (
        "OVERRIDE_APPROVED"
    )
    body = inbound(client, MEMBER, "DENY RIGHT1", handle="h2").json()
    assert body["ignored"] == "code does not match a pending request from you"
    assert status_of(client, "c1") == "OVERRIDE_APPROVED"


def test_duplicate_webhook_delivery_is_ignored(client):
    register(client, "c1", "RIGHT1")
    assert inbound(client, CONTACT, "APPROVE RIGHT1", handle="dup").json()["status"] == (
        "OVERRIDE_APPROVED"
    )
    assert inbound(client, CONTACT, "APPROVE RIGHT1", handle="dup").json()["duplicate"] is True


def test_backend_refuses_to_start_with_placeholder_secrets(tmp_path, monkeypatch):
    monkeypatch.setenv("YSNC_SERVER_DB", str(tmp_path / "server.db"))
    monkeypatch.setenv("OVERRIDE_SIGNING_SECRET", "change-me-generate-a-long-random-secret")
    monkeypatch.setenv("SENDBLUE_WEBHOOK_SECRET", WEBHOOK)
    monkeypatch.setenv("CLIENT_API_TOKEN", TOKEN)
    from app import config

    importlib.reload(config)
    from app import main

    importlib.reload(main)
    with pytest.raises(RuntimeError):
        with TestClient(main.app):
            pass


def test_env_file_is_not_read_during_tests():
    # The fixtures rely on env vars winning; a stray backend/.env must not leak in.
    assert not os.path.exists("app/.env")


def test_signing_check_proves_the_shared_secret(client):
    import hmac
    import hashlib

    nonce = "a-long-enough-nonce"
    body = client.get("/signing-check", params={"nonce": nonce}, headers=AUTH).json()
    expected = hmac.new(SIGNING.encode(), nonce.encode(), hashlib.sha256).hexdigest()
    assert body["signature"] == expected


def test_signing_check_needs_the_client_token(client):
    assert client.get("/signing-check", params={"nonce": "a-long-enough-nonce"}).status_code == 401


def test_signing_check_rejects_a_short_nonce(client):
    response = client.get("/signing-check", params={"nonce": "short"}, headers=AUTH)
    assert response.status_code == 400
