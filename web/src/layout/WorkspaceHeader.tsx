import { Brand, Header } from '@neoui/react';
import type { Session } from '../api/types.js';
import { useI18n } from '../i18n.js';
import { ThemeSwitch } from '../theme/ThemeSwitch.js';
import { LocaleSwitch } from './LocaleSwitch.js';

export function WorkspaceHeader({
  session,
  locale,
  onLocale,
}: {
  session: Session;
  locale: string;
  onLocale: (locale: string) => void;
}) {
  const { t } = useI18n();
  const userLabel = session.name ?? session.email ?? session.subject;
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
        <span>
          <span className="neo-visually-hidden">{t('app.user')}: </span>
          {userLabel}
        </span>
      }
    />
  );
}
