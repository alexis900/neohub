export function applicationIdFromHash(hash: string): string | null {
  const match = /^#\/applications\/([^/?#]+)/.exec(hash);
  if (!match?.[1]) return null;
  try {
    return decodeURIComponent(match[1]);
  } catch {
    return null;
  }
}
