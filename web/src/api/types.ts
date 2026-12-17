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
