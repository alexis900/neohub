-- Services and instances: deployable components and their concrete endpoints.

CREATE TABLE services (
    id             UUID PRIMARY KEY,
    application_id UUID NOT NULL REFERENCES applications (id) ON DELETE CASCADE,
    key            TEXT NOT NULL CHECK (key ~ '^[a-z][a-z0-9-]{0,62}$'),
    kind           TEXT NOT NULL CHECK (kind IN ('api', 'web', 'worker', 'oidc', 'proxy')),
    name           TEXT NOT NULL CHECK (char_length(btrim(name)) BETWEEN 1 AND 120),
    description    TEXT NOT NULL DEFAULT '' CHECK (char_length(description) <= 500),
    capabilities   JSONB NOT NULL DEFAULT '[]'::jsonb
                       CHECK (
                           jsonb_typeof(capabilities) = 'array'
                           AND capabilities <@ '["health", "meta", "openapi", "catalog"]'::jsonb
                       ),
    revision       BIGINT NOT NULL DEFAULT 1 CHECK (revision > 0),
    created_at     TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at     TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE (application_id, key)
);

CREATE INDEX services_application ON services (application_id, id DESC);
CREATE INDEX services_kind ON services (kind);

CREATE TABLE service_instances (
    id               UUID PRIMARY KEY,
    service_id       UUID NOT NULL REFERENCES services (id) ON DELETE CASCADE,
    installation_id  UUID NOT NULL REFERENCES installations (id) ON DELETE RESTRICT,
    base_url         TEXT NOT NULL CHECK (char_length(base_url) BETWEEN 1 AND 2048),
    status           TEXT NOT NULL DEFAULT 'active'
                         CHECK (status IN ('active', 'retired')),
    version_detected TEXT CHECK (
                         version_detected IS NULL
                         OR char_length(btrim(version_detected)) BETWEEN 1 AND 64
                     ),
    last_seen_at     TIMESTAMPTZ,
    labels           TEXT[] NOT NULL DEFAULT '{}',
    revision         BIGINT NOT NULL DEFAULT 1 CHECK (revision > 0),
    created_at       TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at       TIMESTAMPTZ NOT NULL DEFAULT now(),
    CHECK (char_length(array_to_string(labels, ',')) <= 1000)
);

CREATE INDEX service_instances_service ON service_instances (service_id, id DESC);
CREATE INDEX service_instances_installation ON service_instances (installation_id);

CREATE TRIGGER services_touch
    BEFORE UPDATE ON services
    FOR EACH ROW EXECUTE FUNCTION directory_touch_revision();

CREATE TRIGGER service_instances_touch
    BEFORE UPDATE ON service_instances
    FOR EACH ROW EXECUTE FUNCTION directory_touch_revision();

CREATE FUNCTION service_instances_match_application() RETURNS trigger
LANGUAGE plpgsql AS $$
BEGIN
    IF NOT EXISTS (
        SELECT 1
          FROM services s
          JOIN installations i ON i.id = NEW.installation_id
         WHERE s.id = NEW.service_id
           AND s.application_id = i.application_id
    ) THEN
        RAISE EXCEPTION 'service instance must match the service application'
            USING ERRCODE = '23514';
    END IF;
    RETURN NEW;
END;
$$;

CREATE TRIGGER service_instances_match_application
    BEFORE INSERT OR UPDATE OF service_id, installation_id ON service_instances
    FOR EACH ROW EXECUTE FUNCTION service_instances_match_application();
