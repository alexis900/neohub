-- Foundation schema: append-only audit log with a SHA-256 chain.

CREATE TABLE audit_events (
    id              UUID PRIMARY KEY,
    at              TIMESTAMPTZ NOT NULL DEFAULT now(),
    actor           TEXT,
    action          TEXT NOT NULL CHECK (char_length(action) BETWEEN 1 AND 120),
    target          TEXT,
    result          TEXT NOT NULL CHECK (result IN ('allowed', 'denied')),
    request_id      TEXT,
    metadata        JSONB NOT NULL DEFAULT '{}'::jsonb,
    metadata_text   TEXT NOT NULL,
    hash            BYTEA NOT NULL,
    prev_hash       BYTEA
);

CREATE INDEX audit_events_at ON audit_events (at, id);

CREATE TABLE audit_chain_head (
    id      BOOLEAN PRIMARY KEY DEFAULT true CHECK (id),
    hash    BYTEA
);

INSERT INTO audit_chain_head (id, hash) VALUES (true, NULL) ON CONFLICT DO NOTHING;

CREATE FUNCTION audit_events_immutable() RETURNS trigger
LANGUAGE plpgsql AS $$
BEGIN
    RAISE EXCEPTION 'audit_events is append-only';
END
$$;

CREATE TRIGGER audit_events_no_update
    BEFORE UPDATE OR DELETE ON audit_events
    FOR EACH ROW EXECUTE FUNCTION audit_events_immutable();
