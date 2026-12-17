import { Button, PageHeader, ProfileSummary } from '@neoui/react';
import type { Session } from '../api/types.js';
import { neoidConsoleUrl } from '../applications/links.js';
import { useI18n } from '../i18n.js';

function formatAuthTime(authTime: number, locale: string): string | null {
  if (!Number.isFinite(authTime) || authTime <= 0) return null;
  const date = new Date(authTime * 1000);
  if (Number.isNaN(date.getTime())) return null;
  return new Intl.DateTimeFormat(locale, {
    dateStyle: 'medium',
    timeStyle: 'short',
  }).format(date);
}

export function AccountView({
  session,
  neoidUrl,
  onSignOut,
  signingOut = false,
}: {
  session: Session;
  neoidUrl: string;
  onSignOut: () => void;
  signingOut?: boolean;
}) {
  const { t, locale } = useI18n();
  const displayName = session.name ?? session.email ?? session.subject;
  const consoleUrl = neoidUrl.trim() ? neoidConsoleUrl(neoidUrl) : null;
  const authenticated = formatAuthTime(session.auth_time, locale) ?? t('account.none');
  const methods = session.amr.length > 0 ? session.amr.join(', ') : t('account.none');
  const details = [
    { term: t('account.identity'), description: displayName },
    { term: t('account.email'), description: session.email ?? t('account.none') },
    { term: t('account.organization'), description: <code>{session.organization.slug}</code> },
    { term: t('account.subject'), description: <code>{session.subject}</code> },
    { term: t('account.aal'), description: String(session.aal) },
    { term: t('account.amr'), description: methods },
    { term: t('account.authenticated'), description: authenticated },
  ];

  return (
    <div>
      <PageHeader
        title={t('account.title')}
        description={t('account.description')}
        actions={
          <>
            <Button
              variant="secondary"
              disabled={!consoleUrl}
              onClick={() => {
                if (consoleUrl) {
                  window.open(consoleUrl, '_blank', 'noopener,noreferrer');
                }
              }}
            >
              {t('account.neoid')}
            </Button>
            <Button
              variant="tertiary"
              loading={signingOut}
              loadingLabel={t('logout.pending')}
              onClick={onSignOut}
            >
              {t('logout')}
            </Button>
          </>
        }
      />
      <ProfileSummary
        details={details}
        permissionsLabel={t('account.permissions')}
        permissions={session.permissions}
        permissionsEmptyLabel={t('account.none')}
        notice={t('account.manage')}
      />
    </div>
  );
}
