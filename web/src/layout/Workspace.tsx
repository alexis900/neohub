import { useEffect, useState } from 'react';
import { Alert, AppShell, SkipLink } from '@neoui/react';
import { ApiError } from '../api/types.js';
import type { ApiClient, Session } from '../api/types.js';
import { AccountView } from '../account/AccountView.js';
import { routeFromHash } from '../app/routing.js';
import { useHashRoute } from '../app/useHashRoute.js';
import { ApplicationDetailPage } from '../applications/Detail.js';
import { ApplicationsPage } from '../applications/List.js';
import { useI18n } from '../i18n.js';
import { WorkspaceHeader } from './WorkspaceHeader.js';
import { WorkspaceSidebar } from './WorkspaceSidebar.js';

export function Workspace({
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
  const hash = useHashRoute();
  const route = routeFromHash(hash);
  const selectedId = route.name === 'application' ? route.id : null;
  const [signingOut, setSigningOut] = useState(false);
  const [logoutError, setLogoutError] = useState(false);

  useEffect(() => {
    document.title = t('app.name');
  }, [t]);

  async function signOut() {
    if (signingOut) return;
    setSigningOut(true);
    setLogoutError(false);
    try {
      const url = await client.logout();
      window.location.assign(url ?? '/');
    } catch (error) {
      if (error instanceof ApiError && error.status === 401) {
        window.location.assign('/');
        return;
      }
      setLogoutError(true);
    } finally {
      setSigningOut(false);
    }
  }

  function openAccount() {
    window.location.hash = '#/account';
  }

  return (
    <>
      <SkipLink>{t('app.skip-link')}</SkipLink>
      <AppShell
        openNavigationLabel={t('app.open-navigation')}
        closeNavigationLabel={t('app.close-navigation')}
        header={
          <WorkspaceHeader
            session={session}
            neoidUrl={neoidUrl}
            locale={locale}
            onLocale={onLocale}
            onAccount={openAccount}
            onSignOut={() => void signOut()}
          />
        }
        sidebar={
          <WorkspaceSidebar
            selectedId={selectedId}
            accountActive={route.name === 'account'}
          />
        }
      >
        {logoutError ? (
          <Alert
            className="neohub-workspace__alert"
            tone="error"
            title={t('logout.error.title')}
          >
            {t('logout.error.description')}
          </Alert>
        ) : null}
        {route.name === 'account' ? (
          <AccountView
            session={session}
            neoidUrl={neoidUrl}
            onSignOut={() => void signOut()}
            signingOut={signingOut}
          />
        ) : selectedId ? (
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
