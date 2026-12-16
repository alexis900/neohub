-- Identity schema: OIDC login requests and opaque application sessions.

CREATE TABLE login_requests (
    id                UUID PRIMARY KEY,
    state             TEXT NOT NULL UNIQUE,
    nonce             TEXT NOT NULL,
    pkce_verifier_enc BYTEA NOT NULL,
    return_to         TEXT,
    expires_at        TIMESTAMPTZ NOT NULL
);

CREATE INDEX login_requests_expires_at ON login_requests (expires_at);

CREATE TABLE hub_sessions (
    id                 UUID PRIMARY KEY,
    token_hash         BYTEA NOT NULL UNIQUE,
    csrf_hash          BYTEA NOT NULL,
    subject            TEXT NOT NULL,
    organization_id    TEXT NOT NULL,
    organization_slug  TEXT NOT NULL,
    permissions        TEXT[] NOT NULL DEFAULT '{}',
    aal                SMALLINT NOT NULL,
    amr                TEXT[] NOT NULL DEFAULT '{}',
    auth_time          TIMESTAMPTZ NOT NULL,
    nonce              TEXT NOT NULL,
    sid                TEXT,
    display_name       TEXT,
    email              TEXT,
    access_token_enc   BYTEA NOT NULL,
    refresh_token_enc  BYTEA,
    id_token_enc       BYTEA NOT NULL,
    issued_at          TIMESTAMPTZ NOT NULL DEFAULT now(),
    revalidated_at     TIMESTAMPTZ NOT NULL DEFAULT now(),
    access_expires_at  TIMESTAMPTZ NOT NULL,
    idle_expires_at    TIMESTAMPTZ NOT NULL,
    expires_at         TIMESTAMPTZ NOT NULL,
    revoked_at         TIMESTAMPTZ
);

CREATE INDEX hub_sessions_token_hash ON hub_sessions (token_hash);
CREATE INDEX hub_sessions_expires_at ON hub_sessions (expires_at);
