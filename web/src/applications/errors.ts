import { ApiError } from '../api/types.js';

/** Maps application API failures to translated message keys. */
export function applicationErrorKey(error: unknown, context: 'form' | 'delete'): string {
  if (error instanceof ApiError) {
    if (error.type === 'urn:neohub:step-up-required') {
      return context === 'delete'
        ? 'application-delete.error.step-up'
        : 'application-form.error.forbidden';
    }
    if (error.type === 'urn:neohub:csrf') return 'application-form.error.generic';
    if (error.status === 422) return 'application-form.error.validation';
    if (error.status === 412) {
      return context === 'delete'
        ? 'application-delete.error.precondition'
        : 'application-form.error.precondition';
    }
    if (error.status === 409) {
      return context === 'delete'
        ? 'application-delete.error.conflict'
        : 'application-form.error.conflict';
    }
    if (error.status === 403) return 'application-form.error.forbidden';
    if (error.status === 401) return 'application-form.error.session';
  }
  return context === 'delete'
    ? 'application-delete.error.generic'
    : 'application-form.error.generic';
}
