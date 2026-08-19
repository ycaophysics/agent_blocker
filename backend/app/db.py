import json
import os
import sqlite3
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
DATA_DIR = ROOT / "data"


def db_path() -> Path:
    override = os.environ.get("YSNC_SERVER_DB")
    if override:
        return Path(override)
    return DATA_DIR / "ysnc-server.db"


def connect() -> sqlite3.Connection:
    path = db_path()
    path.parent.mkdir(parents=True, exist_ok=True)
    conn = sqlite3.connect(path)
    conn.row_factory = sqlite3.Row
    conn.execute(
        """
        CREATE TABLE IF NOT EXISTS overrides (
            commitment_id TEXT PRIMARY KEY,
            task TEXT NOT NULL,
            reason TEXT NOT NULL,
            code TEXT NOT NULL,
            display_name TEXT NOT NULL,
            contact_phone TEXT NOT NULL,
            member_phones TEXT NOT NULL DEFAULT '[]',
            status TEXT NOT NULL,
            approver TEXT,
            decided_at TEXT,
            signature TEXT,
            created_at TEXT NOT NULL
        )
        """
    )
    conn.execute(
        """
        CREATE TABLE IF NOT EXISTS inbound (
            message_handle TEXT PRIMARY KEY,
            from_number TEXT,
            content TEXT,
            created_at TEXT NOT NULL
        )
        """
    )
    conn.execute(
        """
        CREATE TABLE IF NOT EXISTS decision_log (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            commitment_id TEXT,
            from_number TEXT,
            outcome TEXT NOT NULL,
            detail TEXT NOT NULL DEFAULT '',
            created_at TEXT NOT NULL
        )
        """
    )
    conn.commit()
    return conn


def encode_members(members: list[str]) -> str:
    return json.dumps([m.strip() for m in members if m and m.strip()])


def decode_members(raw: str | None) -> list[str]:
    """Read a member list written as JSON, or as the comma string older builds wrote."""
    if not raw:
        return []
    text = raw.strip()
    if text.startswith("["):
        try:
            parsed = json.loads(text)
        except json.JSONDecodeError:
            return []
        return [str(item).strip() for item in parsed if str(item).strip()]
    return [part.strip() for part in text.split(",") if part.strip()]


def authorized_numbers(row: sqlite3.Row) -> list[str]:
    """Exactly the numbers the override request was sent to."""
    numbers = [row["contact_phone"]] if row["contact_phone"] else []
    numbers.extend(decode_members(row["member_phones"]))
    return numbers


def log_decision(
    conn: sqlite3.Connection,
    commitment_id: str | None,
    from_number: str | None,
    outcome: str,
    detail: str = "",
) -> None:
    from datetime import datetime, timezone

    conn.execute(
        "INSERT INTO decision_log(commitment_id, from_number, outcome, detail, created_at)"
        " VALUES (?, ?, ?, ?, ?)",
        (
            commitment_id,
            from_number,
            outcome,
            detail,
            datetime.now(timezone.utc).isoformat(),
        ),
    )
    conn.commit()
