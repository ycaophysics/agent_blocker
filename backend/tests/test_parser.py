from app.parser import parse_decision


def test_approve_with_code():
    parsed = parse_decision("APPROVE 7K2M9Q")
    assert parsed is not None
    assert parsed.approved is True
    assert parsed.code == "7K2M9Q"


def test_deny_with_code():
    parsed = parse_decision("please DENY ABC123 thanks")
    assert parsed is not None
    assert parsed.approved is False
    assert parsed.code == "ABC123"


def test_bare_yes():
    parsed = parse_decision("YES")
    assert parsed is not None
    assert parsed.approved is True
    assert parsed.code is None


def test_ignores_ordinary_text():
    assert parse_decision("I saw the message") is None
