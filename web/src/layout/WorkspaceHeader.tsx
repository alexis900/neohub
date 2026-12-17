import { AccountMenu, Brand, Header } from '@neoui/react';
import type { Session } from '../api/types.js';
import { neoidConsoleUrl } from '../applications/links.js';
import { useI18n } from '../i18n.js';
import { ThemeSwitch } from '../theme/ThemeSwitch.js';
import { LocaleSwitch } from './LocaleSwitch.js';

export function WorkspaceHeader({
  session,
  neoidUrl,
  locale,
  onLocale,
  onAccount,
  onSignOut,
}: {
  session: Session;
  neoidUrl: string;
  locale: string;
  onLocale: (locale: string) => void;
  onAccount: () => void;
  onSignOut: () => void;
}) {
  const { t } = useI18n();
  const displayName = session.name ?? session.email ?? session.subject;
  const email = session.name ? (session.email ?? undefined) : undefined;
  const consoleUrl = neoidUrl.trim() ? neoidConsoleUrl(neoidUrl) : null;
  return (
    <Header
      breadcrumb={<Brand name={t('app.name')} />}
      organization={
        <span>
          <span className="neo-visually-hidden">{t('app.organization')}: </span>
          {session.organization.slug}
        </span>
      }
      actions={
        <>
          <ThemeSwitch size="sm" />
          <LocaleSwitch locale={locale} onLocale={onLocale} />
        </>
      }
      user={
        <AccountMenu
          name={displayName}
          email={email}
          triggerLabel={t('account.menu')}
          accountLabel={t('account.open')}
          onAccount={onAccount}
          providerLabel={t('account.neoid')}
          providerDisabled={!consoleUrl}
          onProvider={() => {
            if (consoleUrl) {
              window.open(consoleUrl, '_blank', 'noopener,noreferrer');
            }
          }}
          signOutLabel={t('logout')}
          onSignOut={onSignOut}
        />
      }
    />
  );
}
