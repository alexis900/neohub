export type WorkspaceRoute =
  | { name: 'applications' }
  | { name: 'application'; id: string }
  | { name: 'account' };

export function applicationIdFromHash(hash: string): string | null {
  const match = /^#\/applications\/([^/?#]+)/.exec(hash);
  if (!match?.[1]) return null;
  try {
    return decodeURIComponent(match[1]);
  } catch {
    return null;
  }
}

export function routeFromHash(hash: string): WorkspaceRoute {
  if (/^#\/account\/?$/.test(hash)) return { name: 'account' };
  const id = applicationIdFromHash(hash);
  return id ? { name: 'application', id } : { name: 'applications' };
}
