export function neoidConsoleUrl(base: string): string {
  const trimmed = base.replace(/\/+$/, '');
  return `${trimmed}/app/`;
}
