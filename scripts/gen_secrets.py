"""Print a ready-to-paste secret block for backend/.env.

Usage:  python scripts/gen_secrets.py
"""

import secrets

if __name__ == "__main__":
    print("SENDBLUE_WEBHOOK_SECRET=" + secrets.token_urlsafe(32))
    print("OVERRIDE_SIGNING_SECRET=" + secrets.token_urlsafe(48))
    print("CLIENT_API_TOKEN=" + secrets.token_urlsafe(32))
    print()
    print("Paste OVERRIDE_SIGNING_SECRET and CLIENT_API_TOKEN into the desktop app")
    print("under Settings, and SENDBLUE_WEBHOOK_SECRET into the Sendblue webhook config.")
