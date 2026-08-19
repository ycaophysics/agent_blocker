import hmac
import hashlib


def sign(secret: str, payload: str) -> str:
    digest = hmac.new(secret.encode("utf-8"), payload.encode("utf-8"), hashlib.sha256)
    return digest.hexdigest()


def decision_payload(commitment_id: str, approved: bool, approver: str, decided_at: str) -> str:
    decision = "OVERRIDE_APPROVED" if approved else "OVERRIDE_DENIED"
    return f"{commitment_id}:{decision}:{approver}:{decided_at}"
