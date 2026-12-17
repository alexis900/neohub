import { Badge } from '@neoui/react';
import { useI18n } from '../i18n.js';

const TONES: Record<string, 'neutral' | 'accent' | 'success' | 'warning' | 'danger' | 'info'> = {
  draft: 'neutral',
  available: 'info',
  installed: 'success',
  retired: 'warning',
  hidden: 'neutral',
  active: 'success',
};

export function StatusBadge({ status }: { status: string }) {
  const { t } = useI18n();
  return (
    <Badge tone={TONES[status] ?? 'neutral'}>{t(`status.${status}`)}</Badge>
  );
}

export function InstallationStatusBadge({ status }: { status: string }) {
  const { t } = useI18n();
  return (
    <Badge tone={TONES[status] ?? 'neutral'}>{t(`installation.status.${status}`)}</Badge>
  );
}
