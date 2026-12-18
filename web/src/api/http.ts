import type {
  ApiClient,
  ApplicationDetail,
  InstanceFilters,
  NewApplicationInput,
  NewServiceInput,
  NewServiceInstanceInput,
  Page,
  Service,
  ServiceFilters,
  ServiceInstance,
  Session,
  Application,
  UpdateApplicationInput,
} from './types.js';
import { ApiError } from './types.js';

function readCookie(name: string): string | null {
  if (typeof document === 'undefined') return null;
  for (const part of document.cookie.split(';')) {
    const [key, ...rest] = part.trim().split('=');
    if (key === name) return decodeURIComponent(rest.join('='));
  }
  return null;
}

function csrfToken(): string | null {
  return readCookie('__Host-neohub_csrf') ?? readCookie('neohub_csrf');
}

async function request(path: string, init?: RequestInit): Promise<Response> {
  const method = (init?.method ?? 'GET').toUpperCase();
  const mutating = ['POST', 'PUT', 'PATCH', 'DELETE'].includes(method);
  const csrf = mutating ? csrfToken() : null;
  return fetch(path, {
    ...init,
    credentials: 'include',
    headers: {
      Accept: 'application/json',
      'Content-Type': 'application/json',
      ...(csrf ? { 'X-CSRF-Token': csrf } : {}),
      ...(init?.headers ?? {}),
    },
  });
}

async function problemType(response: Response): Promise<string | null> {
  try {
    const body = (await response.clone().json()) as { type?: unknown };
    return typeof body.type === 'string' ? body.type : null;
  } catch {
    return null;
  }
}

async function json<T>(path: string, init?: RequestInit): Promise<T> {
  const response = await request(path, init);
  if (!response.ok) {
    const type = await problemType(response);
    throw new ApiError(response.status, type);
  }
  return (await response.json()) as T;
}

function queryString(filters: Record<string, unknown> = {}): string {
  const params = new URLSearchParams();
  for (const [key, value] of Object.entries(filters)) {
    if (value !== undefined && value !== null && String(value).trim() !== '') {
      params.set(key, String(value));
    }
  }
  const serialized = params.toString();
  return serialized ? `?${serialized}` : '';
}

/** Real API adapter. The opaque session lives in an HttpOnly cookie. */
export const httpClient: ApiClient = {
  getSession() {
    return json<Session>('/v1/auth/session');
  },
  async logout() {
    const body = await json<{ logout_url: string | null }>('/v1/auth/logout', {
      method: 'POST',
    });
    return body.logout_url;
  },
  listApplications(filters) {
    return json<Page<Application>>(`/v1/applications${queryString(filters)}`);
  },
  async getApplication(id) {
    const response = await request(`/v1/applications/${encodeURIComponent(id)}`);
    if (!response.ok) {
      throw new ApiError(response.status, await problemType(response));
    }
    const detail = (await response.json()) as ApplicationDetail;
    const etag = response.headers.get('ETag');
    return etag ? { ...detail, revision: etag } : detail;
  },
  createApplication(input: NewApplicationInput) {
    return json<Application>('/v1/applications', {
      method: 'POST',
      body: JSON.stringify(input),
    });
  },
  updateApplication(id: string, revision: string, input: UpdateApplicationInput) {
    return json<Application>(`/v1/applications/${encodeURIComponent(id)}`, {
      method: 'PUT',
      headers: { 'If-Match': revision },
      body: JSON.stringify(input),
    });
  },
  async deleteApplication(id: string, revision: string) {
    const response = await request(`/v1/applications/${encodeURIComponent(id)}`, {
      method: 'DELETE',
      headers: { 'If-Match': revision },
    });
    if (!response.ok) {
      throw new ApiError(response.status, await problemType(response));
    }
  },
  listServices(filters?: ServiceFilters) {
    return json<Page<Service>>(`/v1/services${queryString(filters)}`);
  },
  listInstances(filters?: InstanceFilters) {
    return json<Page<ServiceInstance>>(`/v1/instances${queryString(filters)}`);
  },
  createService(input: NewServiceInput) {
    return json<Service>('/v1/services', {
      method: 'POST',
      body: JSON.stringify(input),
    });
  },
  createInstance(input: NewServiceInstanceInput) {
    return json<ServiceInstance>('/v1/instances', {
      method: 'POST',
      body: JSON.stringify(input),
    });
  },
};
