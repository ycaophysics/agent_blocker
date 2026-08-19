"""Phone number comparison.

Sendblue reports numbers in E.164, but people type them in many shapes. All
comparisons are done on digits, matched by suffix, so "+1 (555) 555-0123",
"15555550123" and "555-0123" resolve to the same person.
"""

from __future__ import annotations

import re

MIN_SUFFIX = 7
MAX_SUFFIX = 10


def digits(raw: str | None) -> str:
    return re.sub(r"\D", "", raw or "")


def same_phone(left: str | None, right: str | None) -> bool:
    a, b = digits(left), digits(right)
    if not a or not b:
        return False
    width = min(len(a), len(b), MAX_SUFFIX)
    if width < MIN_SUFFIX:
        return a == b
    return a[-width:] == b[-width:]


def any_phone_matches(sender: str | None, candidates: list[str]) -> bool:
    return any(same_phone(sender, candidate) for candidate in candidates)
