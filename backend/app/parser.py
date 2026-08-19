from __future__ import annotations

import re
from dataclasses import dataclass


APPROVE = re.compile(r"\b(APPROVE|YES|ALLOW)\s+([A-Z0-9]{6})\b", re.IGNORECASE)
DENY = re.compile(r"\b(DENY|NO|REJECT)\s+([A-Z0-9]{6})\b", re.IGNORECASE)
APPROVE_BARE = re.compile(r"^\s*(APPROVE|YES|ALLOW)\s*$", re.IGNORECASE)
DENY_BARE = re.compile(r"^\s*(DENY|NO|REJECT)\s*$", re.IGNORECASE)


@dataclass
class ParsedDecision:
    approved: bool
    code: str | None


def parse_decision(text: str) -> ParsedDecision | None:
    if not text:
        return None
    if match := APPROVE.search(text):
        return ParsedDecision(True, match.group(2).upper())
    if match := DENY.search(text):
        return ParsedDecision(False, match.group(2).upper())
    if APPROVE_BARE.match(text):
        return ParsedDecision(True, None)
    if DENY_BARE.match(text):
        return ParsedDecision(False, None)
    return None
