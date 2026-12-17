-- Application directory: applications, releases, environments and installations.

CREATE TABLE environments (
    id          UUID PRIMARY KEY,
    key         TEXT NOT NULL UNIQUE CHECK (key ~ '^[a-z][a-z0-9-]{0,62}$'),
    name        TEXT NOT NULL CHECK (char_length(btrim(name)) BETWEEN 1 AND 120),
    description TEXT NOT NULL DEFAULT '' CHECK (char_length(description) <= 500),
    revision    BIGINT NOT NULL DEFAULT 1 CHECK (revision > 0),
    created_at  TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at  TIMESTAMPTZ NOT NULL DEFAULT now()
);

INSERT INTO environments (id, key, name, description) VALUES
    ('0199b000-0000-7000-8000-000000000001', 'homelab', 'Homelab',
     'Infraestructura doméstica principal'),
    ('0199b000-0000-7000-8000-000000000002', 'laboratory', 'Laboratorio',
     'Entorno de pruebas y validación')
ON CONFLICT (key) DO NOTHING;

CREATE TABLE applications (
    id                     UUID PRIMARY KEY,
    slug                   TEXT NOT NULL UNIQUE CHECK (slug ~ '^[a-z][a-z0-9-]{0,62}$'),
    name                   TEXT NOT NULL CHECK (char_length(btrim(name)) BETWEEN 1 AND 120),
    summary                TEXT NOT NULL DEFAULT '' CHECK (char_length(summary) <= 300),
    description_md         TEXT NOT NULL DEFAULT '' CHECK (char_length(description_md) <= 50000),
    homepage_url           TEXT CHECK (homepage_url IS NULL OR char_length(homepage_url) <= 2048),
    docs_url               TEXT CHECK (docs_url IS NULL OR char_length(docs_url) <= 2048),
    icon_url               TEXT CHECK (icon_url IS NULL OR char_length(icon_url) <= 2048),
    status                 TEXT NOT NULL DEFAULT 'draft'
                               CHECK (status IN ('draft', 'available', 'retired', 'hidden')),
    owner_organization_id  TEXT NOT NULL CHECK (char_length(owner_organization_id) BETWEEN 1 AND 128),
    neoid_application_slug TEXT CHECK (
                               neoid_application_slug IS NULL
                               OR neoid_application_slug ~ '^[a-z][a-z0-9]{0,62}$'
                           ),
    distribution_package   TEXT CHECK (
                               distribution_package IS NULL
                               OR char_length(distribution_package) BETWEEN 1 AND 255
                           ),
    labels                 TEXT[] NOT NULL DEFAULT '{}',
    revision               BIGINT NOT NULL DEFAULT 1 CHECK (revision > 0),
    created_at             TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at             TIMESTAMPTZ NOT NULL DEFAULT now(),
    CHECK (char_length(array_to_string(labels, ',')) <= 1000)
);

CREATE INDEX applications_owner_organization ON applications (owner_organization_id, id DESC);
CREATE INDEX applications_labels ON applications USING GIN (labels);

CREATE TABLE application_releases (
    id             UUID PRIMARY KEY,
    application_id UUID NOT NULL REFERENCES applications (id) ON DELETE CASCADE,
    version        TEXT NOT NULL CHECK (char_length(btrim(version)) BETWEEN 1 AND 64),
    channel        TEXT NOT NULL DEFAULT 'stable'
                       CHECK (channel ~ '^[a-z][a-z0-9-]{0,31}$'),
    released_at    TIMESTAMPTZ NOT NULL DEFAULT now(),
    notes_url      TEXT CHECK (notes_url IS NULL OR char_length(notes_url) <= 2048),
    source         TEXT CHECK (source IS NULL OR char_length(source) <= 255),
    created_at     TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE (application_id, version, channel)
);

CREATE INDEX application_releases_application
    ON application_releases (application_id, released_at DESC, id DESC);

CREATE TABLE installations (
    id                UUID PRIMARY KEY,
    application_id    UUID NOT NULL REFERENCES applications (id) ON DELETE RESTRICT,
    environment_id    UUID NOT NULL REFERENCES environments (id) ON DELETE RESTRICT,
    organization_ref  TEXT NOT NULL CHECK (char_length(organization_ref) BETWEEN 1 AND 128),
    base_url          TEXT NOT NULL CHECK (char_length(base_url) BETWEEN 1 AND 2048),
    status            TEXT NOT NULL DEFAULT 'active'
                          CHECK (status IN ('active', 'retired')),
    installed_version TEXT CHECK (
                          installed_version IS NULL
                          OR char_length(btrim(installed_version)) BETWEEN 1 AND 64
                      ),
    installed_at      TIMESTAMPTZ NOT NULL DEFAULT now(),
    revision          BIGINT NOT NULL DEFAULT 1 CHECK (revision > 0),
    created_at        TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at        TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX installations_lookup
    ON installations (organization_ref, application_id, environment_id, status, id DESC);
CREATE INDEX installations_environment ON installations (environment_id);

CREATE FUNCTION directory_touch_revision() RETURNS trigger
LANGUAGE plpgsql AS $$
BEGIN
    NEW.updated_at := now();
    IF NEW.revision = OLD.revision THEN
        NEW.revision := OLD.revision + 1;
    END IF;
    RETURN NEW;
END;
$$;

CREATE TRIGGER applications_touch
    BEFORE UPDATE ON applications
    FOR EACH ROW EXECUTE FUNCTION directory_touch_revision();

CREATE TRIGGER environments_touch
    BEFORE UPDATE ON environments
    FOR EACH ROW EXECUTE FUNCTION directory_touch_revision();

CREATE TRIGGER installations_touch
    BEFORE UPDATE ON installations
    FOR EACH ROW EXECUTE FUNCTION directory_touch_revision();

CREATE FUNCTION applications_slug_immutable() RETURNS trigger
LANGUAGE plpgsql AS $$
BEGIN
    IF NEW.slug IS DISTINCT FROM OLD.slug THEN
        RAISE EXCEPTION 'applications.slug is immutable' USING ERRCODE = '23514';
    END IF;
    RETURN NEW;
END;
$$;

CREATE TRIGGER applications_slug_immutable
    BEFORE UPDATE ON applications
    FOR EACH ROW EXECUTE FUNCTION applications_slug_immutable();
