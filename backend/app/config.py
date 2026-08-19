from pydantic_settings import BaseSettings, SettingsConfigDict

# Values that have shipped in .env.example or in earlier builds. Treating them as
# unset is what stops a default deployment from accepting anybody's approval.
PLACEHOLDERS = {
    "change-me",
    "change-me-generate-a-long-random-secret",
    "changeme",
    "secret",
    "test",
}

MIN_SIGNING_SECRET_LEN = 32
MIN_SHARED_SECRET_LEN = 16


def is_placeholder(value: str) -> bool:
    return value.strip().lower() in PLACEHOLDERS or not value.strip()


class Settings(BaseSettings):
    model_config = SettingsConfigDict(env_file=".env", extra="ignore")

    sendblue_api_key_id: str = ""
    sendblue_api_secret: str = ""
    sendblue_from_number: str = ""
    sendblue_webhook_secret: str = ""
    override_signing_secret: str = ""
    client_api_token: str = ""
    public_base_url: str = "http://127.0.0.1:8787"

    def configuration_errors(self) -> list[str]:
        """Every reason this deployment must not authorize an override."""
        errors: list[str] = []
        if is_placeholder(self.override_signing_secret):
            errors.append(
                "OVERRIDE_SIGNING_SECRET is unset or still the example value. "
                "Generate one with `python scripts/gen_secrets.py`."
            )
        elif len(self.override_signing_secret.strip()) < MIN_SIGNING_SECRET_LEN:
            errors.append(
                f"OVERRIDE_SIGNING_SECRET must be at least {MIN_SIGNING_SECRET_LEN} characters."
            )
        if is_placeholder(self.sendblue_webhook_secret):
            errors.append(
                "SENDBLUE_WEBHOOK_SECRET is unset. Inbound webhooks would be unauthenticated, "
                "so anyone could approve an override."
            )
        elif len(self.sendblue_webhook_secret.strip()) < MIN_SHARED_SECRET_LEN:
            errors.append(
                f"SENDBLUE_WEBHOOK_SECRET must be at least {MIN_SHARED_SECRET_LEN} characters."
            )
        if is_placeholder(self.client_api_token):
            errors.append(
                "CLIENT_API_TOKEN is unset. The desktop client authenticates with it when it "
                "registers an override request."
            )
        elif len(self.client_api_token.strip()) < MIN_SHARED_SECRET_LEN:
            errors.append(
                f"CLIENT_API_TOKEN must be at least {MIN_SHARED_SECRET_LEN} characters."
            )
        return errors


settings = Settings()
