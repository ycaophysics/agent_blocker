from __future__ import annotations

from typing import Protocol

import httpx

from .config import settings


class MessagingProvider(Protocol):
    provider_id: str

    def send_text(self, to_number: str, body: str) -> dict: ...


class SendblueProvider:
    provider_id = "sendblue"

    def __init__(self, api_key_id: str, api_secret: str, from_number: str) -> None:
        self.api_key_id = api_key_id
        self.api_secret = api_secret
        self.from_number = from_number

    def send_text(self, to_number: str, body: str) -> dict:
        response = httpx.post(
            "https://api.sendblue.co/api/send-message",
            headers={
                "sb-api-key-id": self.api_key_id,
                "sb-api-secret-key": self.api_secret,
                "Content-Type": "application/json",
            },
            json={
                "from_number": self.from_number,
                "number": to_number,
                "content": body,
            },
            timeout=30.0,
        )
        response.raise_for_status()
        return response.json()


def get_provider() -> SendblueProvider:
    if not settings.sendblue_api_key_id or not settings.sendblue_api_secret:
        raise RuntimeError("Sendblue credentials are not configured on the backend")
    if not settings.sendblue_from_number:
        raise RuntimeError("SENDBLUE_FROM_NUMBER is not configured")
    return SendblueProvider(
        settings.sendblue_api_key_id,
        settings.sendblue_api_secret,
        settings.sendblue_from_number,
    )
