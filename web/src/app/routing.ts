export type WorkspaceRoute =
  | { name: 'applications' }
  | { name: 'new-application' }
  | { name: 'application'; id: string }
  | { name: 'edit-application'; id: string }
  | { name: 'account' }
  | { name: 'new-service'; id: string }
  | { name: 'new-instance'; id: string; serviceId: string | null };

function decodeSegment(value: string): string | null {
  try {
    return decodeURIComponent(value);
  } catch {
    return null;
  }
}

export function applicationIdFromHash(hash: string): string | null {
  const match = /^#\/applications\/([^/?#]+)\/?$/.exec(hash);
  return match?.[1] ? decodeSegment(match[1]) : null;
}

function parseApplicationSubroute(
  hash: string,
): { kind: 'new-service' | 'new-instance'; id: string; serviceId: string | null } | null {
  const [path, query = ''] = hash.split('?', 2);
  const services = /^#\/applications\/([^/?#]+)\/services\/new\/?$/.exec(path ?? '');
  if (services?.[1]) {
    const id = decodeSegment(services[1]);
    return id ? { kind: 'new-service', id, serviceId: null } : null;
  }
  const instances = /^#\/applications\/([^/?#]+)\/instances\/new\/?$/.exec(path ?? '');
  if (instances?.[1]) {
    const id = decodeSegment(instances[1]);
    if (!id) return null;
    const params = new URLSearchParams(query);
    const service = params.get('service');
    return { kind: 'new-instance', id, serviceId: service ? decodeSegment(service) : null };
  }
  return null;
}

function editApplicationIdFromHash(hash: string): string | null {
  const match = /^#\/applications\/([^/?#]+)\/edit\/?$/.exec(hash.split('?', 2)[0] ?? '');
  return match?.[1] ? decodeSegment(match[1]) : null;
}

export function routeFromHash(hash: string): WorkspaceRoute {
  if (/^#\/account\/?$/.test(hash)) return { name: 'account' };
  if (/^#\/applications\/new\/?$/.test(hash)) return { name: 'new-application' };
  const editId = editApplicationIdFromHash(hash);
  if (editId) return { name: 'edit-application', id: editId };
  const subroute = parseApplicationSubroute(hash);
  if (subroute?.kind === 'new-service') {
    return { name: 'new-service', id: subroute.id };
  }
  if (subroute?.kind === 'new-instance') {
    return { name: 'new-instance', id: subroute.id, serviceId: subroute.serviceId };
  }
  const id = applicationIdFromHash(hash);
  return id ? { name: 'application', id } : { name: 'applications' };
}
