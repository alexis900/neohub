export type ApplicationStatus = 'draft' | 'available' | 'installed' | 'retired' | 'hidden';

export type Application = {
  id: string;
  slug: string;
  name: string;
  summary: string;
  description_md: string;
  homepage_url: string | null;
  docs_url: string | null;
  icon_url: string | null;
  status: ApplicationStatus;
  installed: boolean;
  owner_organization_id: string;
  neoid_application_slug: string | null;
  distribution_package: string | null;
  labels: string[];
  created_at: string;
  updated_at: string;
};

export type Release = {
  id: string;
  application_id: string;
  version: string;
  channel: string;
  released_at: string;
  notes_url: string | null;
  source: string | null;
  created_at: string;
};

export type Installation = {
  id: string;
  application_id: string;
  environment_id: string;
  environment_key: string;
  environment_name: string;
  organization_ref: string;
  base_url: string;
  status: 'active' | 'retired';
  installed_version: string | null;
  installed_at: string;
  created_at: string;
  updated_at: string;
};

export type ApplicationDetail = Application & {
  releases: Release[];
  installations: Installation[];
  /** ETag returned by the API for the last GET; used as `If-Match` on updates. */
  revision?: string;
};

export type NewApplicationInput = {
  slug: string;
  name: string;
  summary?: string;
  description_md?: string;
  homepage_url?: string;
  docs_url?: string;
  icon_url?: string;
  status?: Exclude<ApplicationStatus, 'installed'>;
  neoid_application_slug?: string;
  distribution_package?: string;
  labels?: string[];
};

export type UpdateApplicationInput = Omit<NewApplicationInput, 'slug'> & {
  slug?: string;
};

export type ServiceKind = 'api' | 'web' | 'worker' | 'oidc' | 'proxy';
export type Capability = 'health' | 'meta' | 'openapi' | 'catalog';

export type Service = {
  id: string;
  application_id: string;
  application_slug: string;
  key: string;
  kind: ServiceKind;
  name: string;
  description: string;
  capabilities: Capability[];
  created_at: string;
  updated_at: string;
};

export type ServiceInstance = {
  id: string;
  service_id: string;
  application_id: string;
  installation_id: string;
  environment_id: string;
  environment_key: string;
  environment_name: string;
  base_url: string;
  status: 'active' | 'retired';
  version_detected: string | null;
  last_seen_at: string | null;
  labels: string[];
  created_at: string;
  updated_at: string;
};

export type NewServiceInput = {
  application_id: string;
  key: string;
  kind: ServiceKind;
  name: string;
  description?: string;
  capabilities: Capability[];
};

export type NewServiceInstanceInput = {
  service_id: string;
  installation_id: string;
  base_url: string;
  status?: 'active' | 'retired';
  version_detected?: string;
  labels?: string[];
};

export type Page<T> = {
  items: T[];
  next_cursor: string | null;
};

export type ApplicationFilters = {
  q?: string;
  status?: string;
  label?: string;
  cursor?: string;
  limit?: number;
};

export type ServiceFilters = {
  application_id?: string;
  kind?: ServiceKind;
  environment?: string;
  q?: string;
  cursor?: string;
  limit?: number;
};

export type InstanceFilters = {
  application_id?: string;
  service_id?: string;
  kind?: ServiceKind;
  environment?: string;
  environment_id?: string;
  status?: 'active' | 'retired';
  cursor?: string;
  limit?: number;
};

export type Session = {
  subject: string;
  name: string | null;
  email: string | null;
  organization: { id: string; slug: string };
  permissions: string[];
  aal: number;
  amr: string[];
  auth_time: number;
  csrf_token: string | null;
};

export type ApiClient = {
  getSession(): Promise<Session>;
  logout(): Promise<string | null>;
  listApplications(filters?: ApplicationFilters): Promise<Page<Application>>;
  getApplication(id: string): Promise<ApplicationDetail>;
  createApplication(input: NewApplicationInput): Promise<Application>;
  updateApplication(
    id: string,
    revision: string,
    input: UpdateApplicationInput,
  ): Promise<Application>;
  deleteApplication(id: string, revision: string): Promise<void>;
  listServices(filters?: ServiceFilters): Promise<Page<Service>>;
  listInstances(filters?: InstanceFilters): Promise<Page<ServiceInstance>>;
  createService(input: NewServiceInput): Promise<Service>;
  createInstance(input: NewServiceInstanceInput): Promise<ServiceInstance>;
};

/** Typed API failure carrying the HTTP status and problem type. */
export class ApiError extends Error {
  readonly status: number;
  readonly type: string | null;

  constructor(status: number, type: string | null = null) {
    super(`HTTP ${status}`);
    this.name = 'ApiError';
    this.status = status;
    this.type = type;
  }
}
