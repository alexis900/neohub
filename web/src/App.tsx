import { useEffect, useState } from 'react';
import {
  Alert,
  AppShell,
  Brand,
  Button,
  Header,
  PageHeader,
  Sidebar,
  SidebarGroup,
  SidebarItem,
  SkipLink,
  Stack,
} from '@neoui/react';
import type { ApiClient, Session } from './api/types.js';
import { ApplicationsPage } from './applications/List.js';
import { ApplicationDetailPage } from './applications/Detail.js';
import { I18nProvider, LOCALES, useI18n } from './i18n.js';

export function applicationIdFromHash(hash: string): string | null {
  const match = /^#\/applications\/([^/?#]+)/.exec(hash);
  if (!match?.[1]) return null;
  try {
    return decodeURIComponent(match[1]);
  } catch {
    return null;
  }
}

function LocaleSelect({ locale, onChange }: { locale: string; onChange: (locale: string) => void }) {
  const { t } = useI18n();
  return (
    <label className="neo-locale">
      <span className="neo-visually-hidden">{t('app.language')}</span>
      <select
        className="neo-control neo-control--select neo-locale__select"
        value={locale}
        onChange={(event) => onChange(event.target.value)}
      >
        {LOCALES.map((value) => (
          <option key={value} value={value}>
            {t(`app.language.${value}`)}
          </option>
        ))}
      </select>
    </label>
  );
}

function AuthenticatedApp({
  client,
  session,
  neoidUrl,
  locale,
  onLocale,
}: {
  client: ApiClient;
  session: Session;
  neoidUrl: string;
  locale: string;
  onLocale: (locale: string) => void;
}) {
  const { t } = useI18n();
  const [hash, setHash] = useState(() =>
    typeof window === 'undefined' ? '' : window.location.hash,
  );

  useEffect(() => {
    const update = () => setHash(window.location.hash);
    window.addEventListener('hashchange', update);
    return () => window.removeEventListener('hashchange', update);
  }, []);

  useEffect(() => {
    document.title = t('app.name');
  }, [t]);

  const selectedId = applicationIdFromHash(hash);
  const userLabel = session.name ?? session.email ?? session.subject;

  return (
    <>
      <SkipLink>{t('app.skip-link')}</SkipLink>
      <AppShell
        openNavigationLabel={t('app.open-navigation')}
        closeNavigationLabel={t('app.close-navigation')}
        header={
          <Header
            breadcrumb={<Brand name={t('app.name')} />}
            organization={
              <span>
                <span className="neo-visually-hidden">{t('app.organization')}: </span>
                {session.organization.slug}
              </span>
            }
            actions={<LocaleSelect locale={locale} onChange={onLocale} />}
            user={
              <span>
                <span className="neo-visually-hidden">{t('app.user')}: </span>
                {userLabel}
              </span>
            }
          />
        }
        sidebar={
          <Sidebar label={t('app.navigation')}>
            <SidebarGroup label={t('app.name')}>
              <SidebarItem href="#/" active={selectedId === null}>
                {t('applications.title')}
              </SidebarItem>
            </SidebarGroup>
          </Sidebar>
        }
      >
        {selectedId ? (
          <ApplicationDetailPage
            client={client}
            id={selectedId}
            neoidUrl={neoidUrl}
          />
        ) : (
          <ApplicationsPage client={client} neoidUrl={neoidUrl} />
        )}
      </AppShell>
    </>
  );
}

function SessionGate({
  client,
  neoidUrl,
  locale,
  onLocale,
}: {
  client: ApiClient;
  neoidUrl: string;
  locale: string;
  onLocale: (locale: string) => void;
}) {
  const { t } = useI18n();
  const [session, setSession] = useState<Session | null>(null);
  const [status, setStatus] = useState<'loading' | 'ready' | 'error'>('loading');

  useEffect(() => {
    let active = true;
    client
      .getSession()
      .then((result) => {
        if (!active) return;
        setSession(result);
        setStatus('ready');
      })
      .catch(() => {
        if (!active) return;
        setStatus('error');
      });
    return () => {
      active = false;
    };
  }, [client]);

  if (status === 'loading') {
    return (
      <Stack gap={4}>
        <PageHeader title={t('app.name')} />
        <p role="status">{t('app.session.loading')}</p>
      </Stack>
    );
  }
  if (status === 'error' || !session) {
    const returnTo = typeof window === 'undefined' ? '/' : window.location.pathname;
    return (
      <Stack gap={4}>
        <PageHeader title={t('app.name')} description={t('app.tagline')} />
        <Alert tone="error" title={t('app.session.error')}>
          {t('applications.error.description')}
        </Alert>
        <div>
          <Button
            variant="primary"
            onClick={() => {
              window.location.assign(`/v1/auth/login?return_to=${encodeURIComponent(returnTo)}`);
            }}
          >
            {t('app.sign-in')}
          </Button>
        </div>
      </Stack>
    );
  }

  return (
    <AuthenticatedApp
      client={client}
      session={session}
      neoidUrl={neoidUrl}
      locale={locale}
      onLocale={onLocale}
    />
  );
}

export function App({
  client,
  neoidUrl = 'http://localhost:4173',
}: {
  client: ApiClient;
  neoidUrl?: string;
}) {
  const [locale, setLocale] = useState(() =>
    typeof window === 'undefined' ? 'es' : window.localStorage.getItem('neohub.locale') ?? 'es',
  );

  function changeLocale(next: string) {
    setLocale(next);
    if (typeof window !== 'undefined') {
      window.localStorage.setItem('neohub.locale', next);
    }
  }

  return (
    <I18nProvider locale={locale}>
      <SessionGate
        client={client}
        neoidUrl={neoidUrl}
        locale={locale}
        onLocale={changeLocale}
      />
    </I18nProvider>
  );
}
