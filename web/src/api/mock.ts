import type {
  ApiClient,
  Application,
  ApplicationDetail,
  ApplicationFilters,
  InstanceFilters,
  NewApplicationInput,
  NewServiceInput,
  NewServiceInstanceInput,
  Page,
  Service,
  ServiceFilters,
  ServiceInstance,
  Session,
  UpdateApplicationInput,
} from './types.js';
import { ApiError } from './types.js';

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

const revisions = new Map<string, string>([
  ['01900000-0000-7000-8000-000000000001', '"1"'],
  ['01900000-0000-7000-8000-000000000002', '"1"'],
]);

const services: Service[] = [
  {
    id: '01900000-0000-7000-8000-000000000401',
    application_id: '01900000-0000-7000-8000-000000000001',
    application_slug: 'neoid',
    key: 'oidc',
    kind: 'oidc',
    name: 'NeoID OIDC',
    description: 'Proveedor OpenID Connect y API de administración.',
    capabilities: ['health', 'meta', 'openapi'],
    created_at: '2026-12-01T09:00:00Z',
    updated_at: '2026-12-15T10:30:00Z',
  },
  {
    id: '01900000-0000-7000-8000-000000000402',
    application_id: '01900000-0000-7000-8000-000000000001',
    application_slug: 'neoid',
    key: 'console',
    kind: 'web',
    name: 'Consola NeoID',
    description: 'Interfaz web de organizaciones y usuarios.',
    capabilities: ['health', 'meta'],
    created_at: '2026-12-01T09:00:00Z',
    updated_at: '2026-12-15T10:30:00Z',
  },
  {
    id: '01900000-0000-7000-8000-000000000403',
    application_id: '01900000-0000-7000-8000-000000000001',
    application_slug: 'neoid',
    key: 'notifier',
    kind: 'worker',
    name: 'Notificaciones',
    description: 'Trabajador de envío de correo.',
    capabilities: ['health'],
    created_at: '2026-12-01T09:00:00Z',
    updated_at: '2026-12-15T10:30:00Z',
  },
];

const instances: ServiceInstance[] = [
  {
    id: '01900000-0000-7000-8000-000000000501',
    service_id: '01900000-0000-7000-8000-000000000401',
    application_id: '01900000-0000-7000-8000-000000000001',
    installation_id: '01900000-0000-7000-8000-000000000201',
    environment_id: '01900000-0000-7000-8000-000000000301',
    environment_key: 'homelab',
    environment_name: 'Homelab',
    base_url: 'https://neoid.home.arpa',
    status: 'active',
    version_detected: '0.5.0',
    last_seen_at: '2026-12-15T11:05:00Z',
    labels: ['identity', 'backend'],
    created_at: '2026-12-15T11:00:00Z',
    updated_at: '2026-12-15T11:05:00Z',
  },
  {
    id: '01900000-0000-7000-8000-000000000502',
    service_id: '01900000-0000-7000-8000-000000000402',
    application_id: '01900000-0000-7000-8000-000000000001',
    installation_id: '01900000-0000-7000-8000-000000000201',
    environment_id: '01900000-0000-7000-8000-000000000301',
    environment_key: 'homelab',
    environment_name: 'Homelab',
    base_url: 'https://neoid.home.arpa/app/',
    status: 'active',
    version_detected: '0.5.0',
    last_seen_at: '2026-12-15T11:05:00Z',
    labels: ['identity', 'frontend'],
    created_at: '2026-12-15T11:00:00Z',
    updated_at: '2026-12-15T11:05:00Z',
  },
];

const session: Session = {
  subject: 'mock-user',
  name: 'Usuario de prueba',
  email: 'user@example.test',
  organization: { id: 'org-homelab', slug: 'homelab' },
  permissions: [
    'neohub.app.read',
    'neohub.app.manage',
    'neohub.service.read',
    'neohub.service.manage',
  ],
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
    return { ...found, revision: revisions.get(found.id) ?? '"1"' };
  },
  async createApplication(input: NewApplicationInput) {
    if (applications.some((item) => item.slug === input.slug)) {
      throw new ApiError(409, 'urn:neohub:conflict');
    }
    const now = new Date().toISOString();
    const id = `mock-app-${applications.length + 1}`;
    const created: ApplicationDetail = {
      id,
      slug: input.slug,
      name: input.name,
      summary: input.summary ?? '',
      description_md: input.description_md ?? '',
      homepage_url: input.homepage_url?.trim() || null,
      docs_url: input.docs_url?.trim() || null,
      icon_url: input.icon_url?.trim() || null,
      status: input.status ?? 'draft',
      installed: false,
      owner_organization_id: session.organization.id,
      neoid_application_slug: input.neoid_application_slug?.trim() || null,
      distribution_package: input.distribution_package?.trim() || null,
      labels: input.labels ?? [],
      created_at: now,
      updated_at: now,
      releases: [],
      installations: [],
    };
    applications.push(created);
    revisions.set(id, '"1"');
    return created;
  },
  async updateApplication(id: string, revision: string, input: UpdateApplicationInput) {
    const index = applications.findIndex((item) => item.id === id);
    if (index < 0) throw new ApiError(404, 'urn:neohub:not-found');
    if ((revisions.get(id) ?? '"1"') !== revision) {
      throw new ApiError(412, 'urn:neohub:precondition-failed');
    }
    const current = applications[index]!;
    const updated: ApplicationDetail = {
      ...current,
      name: input.name ?? current.name,
      summary: input.summary ?? current.summary,
      description_md: input.description_md ?? current.description_md,
      homepage_url:
        input.homepage_url !== undefined
          ? input.homepage_url.trim() || null
          : current.homepage_url,
      docs_url:
        input.docs_url !== undefined ? input.docs_url.trim() || null : current.docs_url,
      icon_url:
        input.icon_url !== undefined ? input.icon_url.trim() || null : current.icon_url,
      status: input.status ?? current.status,
      neoid_application_slug:
        input.neoid_application_slug !== undefined
          ? input.neoid_application_slug.trim() || null
          : current.neoid_application_slug,
      distribution_package:
        input.distribution_package !== undefined
          ? input.distribution_package.trim() || null
          : current.distribution_package,
      labels: input.labels ?? current.labels,
      updated_at: new Date().toISOString(),
    };
    applications[index] = updated;
    const previous = Number.parseInt((revisions.get(id) ?? '"1"').replaceAll('"', ''), 10) || 1;
    revisions.set(id, `"${previous + 1}"`);
    return updated;
  },
  async deleteApplication(id: string, revision: string) {
    const index = applications.findIndex((item) => item.id === id);
    if (index < 0) throw new ApiError(404, 'urn:neohub:not-found');
    if ((revisions.get(id) ?? '"1"') !== revision) {
      throw new ApiError(412, 'urn:neohub:precondition-failed');
    }
    if ((applications[index]?.installations.length ?? 0) > 0) {
      throw new ApiError(409, 'urn:neohub:conflict');
    }
    applications.splice(index, 1);
    revisions.delete(id);
  },
  async listServices(filters: ServiceFilters = {}) {
    const page = services.filter((item) => {
      if (filters.application_id && item.application_id !== filters.application_id) return false;
      if (filters.kind && item.kind !== filters.kind) return false;
      if (filters.environment) {
        const hasEnvironment = instances.some(
          (instance) =>
            instance.service_id === item.id && instance.environment_key === filters.environment,
        );
        if (!hasEnvironment) return false;
      }
      if (filters.q) {
        const needle = filters.q.toLowerCase();
        const haystack = `${item.name} ${item.key} ${item.description}`.toLowerCase();
        if (!haystack.includes(needle)) return false;
      }
      return true;
    });
    const limit = Math.min(Math.max(filters.limit ?? 50, 1), 100);
    const start = filters.cursor ? Number.parseInt(filters.cursor, 10) || 0 : 0;
    const items = page.slice(start, start + limit);
    const next = start + limit < page.length ? String(start + limit) : null;
    return { items, next_cursor: next } satisfies Page<Service>;
  },
  async listInstances(filters: InstanceFilters = {}) {
    const page = instances.filter((item) => {
      if (filters.application_id && item.application_id !== filters.application_id) return false;
      if (filters.service_id && item.service_id !== filters.service_id) return false;
      if (filters.environment && item.environment_key !== filters.environment) return false;
      if (filters.environment_id && item.environment_id !== filters.environment_id) return false;
      if (filters.status && item.status !== filters.status) return false;
      if (filters.kind) {
        const service = services.find((candidate) => candidate.id === item.service_id);
        if (!service || service.kind !== filters.kind) return false;
      }
      return true;
    });
    const limit = Math.min(Math.max(filters.limit ?? 50, 1), 100);
    const start = filters.cursor ? Number.parseInt(filters.cursor, 10) || 0 : 0;
    const items = page.slice(start, start + limit);
    const next = start + limit < page.length ? String(start + limit) : null;
    return { items, next_cursor: next } satisfies Page<ServiceInstance>;
  },
  async createService(input: NewServiceInput) {
    const application = applications.find((item) => item.id === input.application_id);
    const now = new Date().toISOString();
    const created: Service = {
      id: `mock-service-${services.length + 1}`,
      application_id: input.application_id,
      application_slug: application?.slug ?? '',
      key: input.key,
      kind: input.kind,
      name: input.name,
      description: input.description ?? '',
      capabilities: input.capabilities,
      created_at: now,
      updated_at: now,
    };
    services.push(created);
    return created;
  },
  async createInstance(input: NewServiceInstanceInput) {
    const service = services.find((item) => item.id === input.service_id);
    const installation = applications
      .flatMap((item) => item.installations)
      .find((item) => item.id === input.installation_id);
    const now = new Date().toISOString();
    const created: ServiceInstance = {
      id: `mock-instance-${instances.length + 1}`,
      service_id: input.service_id,
      application_id: service?.application_id ?? '',
      installation_id: input.installation_id,
      environment_id: installation?.environment_id ?? '',
      environment_key: installation?.environment_key ?? '',
      environment_name: installation?.environment_name ?? '',
      base_url: input.base_url,
      status: input.status ?? 'active',
      version_detected: input.version_detected ?? null,
      last_seen_at: null,
      labels: input.labels ?? [],
      created_at: now,
      updated_at: now,
    };
    instances.push(created);
    return created;
  },
};
