import type {
  ApiClient,
  Application,
  ApplicationDetail,
  ApplicationFilters,
  Page,
  Session,
} from './types.js';

const applications: ApplicationDetail[] = [
  {
    id: '01900000-0000-7000-8000-000000000001',
    slug: 'neoid',
    name: 'NeoID',
    summary: 'Proveedor de identidad y consola de organizaciones.',
    description_md: 'Identidad delegada para el ecosistema Neo.',
    homepage_url: 'https://neoid.home.arpa',
    docs_url: 'https://docs.home.arpa/neoid',
    icon_url: null,
    status: 'installed',
    installed: true,
    owner_organization_id: 'org-homelab',
    neoid_application_slug: 'neoid',
    distribution_package: 'neostore/neoid',
    labels: ['identity', 'backend'],
    created_at: '2026-12-01T09:00:00Z',
    updated_at: '2026-12-15T10:30:00Z',
    releases: [
      {
        id: '01900000-0000-7000-8000-000000000101',
        application_id: '01900000-0000-7000-8000-000000000001',
        version: '0.5.0',
        channel: 'stable',
        released_at: '2026-12-15T10:00:00Z',
        notes_url: 'https://docs.home.arpa/neoid/releases/0.5.0',
        source: 'ghcr.io/alexis900/neoid:0.5.0',
        created_at: '2026-12-15T10:05:00Z',
      },
    ],
    installations: [
      {
        id: '01900000-0000-7000-8000-000000000201',
        application_id: '01900000-0000-7000-8000-000000000001',
        environment_id: '01900000-0000-7000-8000-000000000301',
        environment_key: 'homelab',
        environment_name: 'Homelab',
        organization_ref: 'org-homelab',
        base_url: 'https://neoid.home.arpa',
        status: 'active',
        installed_version: '0.5.0',
        installed_at: '2026-12-15T11:00:00Z',
        created_at: '2026-12-15T11:00:00Z',
        updated_at: '2026-12-15T11:00:00Z',
      },
    ],
  },
  {
    id: '01900000-0000-7000-8000-000000000002',
    slug: 'neohub',
    name: 'NeoHub',
    summary: 'Registro y centro de operaciones del ecosistema Neo.',
    description_md: 'Aplicaciones, servicios, salud e integraciones.',
    homepage_url: null,
    docs_url: 'https://docs.home.arpa/neohub',
    icon_url: null,
    status: 'available',
    installed: false,
    owner_organization_id: 'org-homelab',
    neoid_application_slug: 'neohub',
    distribution_package: null,
    labels: ['ops', 'backend'],
    created_at: '2026-12-02T09:00:00Z',
    updated_at: '2026-12-10T09:00:00Z',
    releases: [],
    installations: [],
  },
];

const session: Session = {
  subject: 'mock-user',
  name: 'Usuario de prueba',
  email: 'user@example.test',
  organization: { id: 'org-homelab', slug: 'homelab' },
  permissions: ['neohub.app.read', 'neohub.app.manage'],
  aal: 2,
  amr: ['pwd', 'otp'],
  auth_time: Math.floor(Date.now() / 1000),
  csrf_token: 'mock-csrf',
};

function matches(application: Application, filters: ApplicationFilters): boolean {
  if (filters.q) {
    const needle = filters.q.toLowerCase();
    const haystack = `${application.name} ${application.slug} ${application.summary}`.toLowerCase();
    if (!haystack.includes(needle)) return false;
  }
  if (filters.status && application.status !== filters.status) return false;
  if (filters.label && !application.labels.includes(filters.label)) return false;
  return true;
}

/** In-memory adapter used in development without a running API. */
export const mockClient: ApiClient = {
  async getSession() {
    return session;
  },
  async logout() {
    return null;
  },
  async listApplications(filters = {}) {
    const page = applications.filter((item) => matches(item, filters));
    const limit = Math.min(Math.max(filters.limit ?? 50, 1), 100);
    const start = filters.cursor ? Number.parseInt(filters.cursor, 10) || 0 : 0;
    const items = page.slice(start, start + limit).map(({ releases: _r, installations: _i, ...app }) => app);
    const next = start + limit < page.length ? String(start + limit) : null;
    return { items, next_cursor: next } satisfies Page<Application>;
  },
  async getApplication(id) {
    const found = applications.find((item) => item.id === id || item.slug === id);
    if (!found) throw new Error('not found');
    return found;
  },
};
