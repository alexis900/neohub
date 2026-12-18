import { useEffect, useState } from 'react';
import { Alert, AppShell, SkipLink } from '@neoui/react';
import { ApiError } from '../api/types.js';
import type { ApiClient, Session } from '../api/types.js';
import { AccountView } from '../account/AccountView.js';
import { routeFromHash } from '../app/routing.js';
import { useHashRoute } from '../app/useHashRoute.js';
import { ApplicationFormPage } from '../applications/ApplicationFormPage.js';
import { ApplicationDetailPage } from '../applications/Detail.js';
import { ApplicationsPage } from '../applications/List.js';
import { useI18n } from '../i18n.js';
import { InstanceFormPage } from '../services/InstanceFormPage.js';
import { ServiceFormPage } from '../services/ServiceFormPage.js';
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
  const selectedId =
    route.name === 'application' ||
    route.name === 'edit-application' ||
    route.name === 'new-service' ||
    route.name === 'new-instance'
      ? route.id
      : null;
  const accountActive = route.name === 'account';
  const canManageApplications = session.permissions.includes('neohub.app.manage');
  const canReadServices = session.permissions.includes('neohub.service.read');
  const canManageServices = session.permissions.includes('neohub.service.manage');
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

  function openApplication(id: string) {
    window.location.hash = `#/applications/${encodeURIComponent(id)}`;
  }

  function openApplications() {
    window.location.hash = '#/';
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
            accountActive={accountActive}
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
        ) : route.name === 'new-application' ? (
          <ApplicationFormPage
            client={client}
            onDone={openApplication}
            onCancel={openApplications}
          />
        ) : route.name === 'edit-application' ? (
          <ApplicationFormPage
            client={client}
            applicationId={route.id}
            onDone={openApplication}
            onCancel={() => openApplication(route.id)}
          />
        ) : route.name === 'new-service' ? (
          <ServiceFormPage
            client={client}
            applicationId={route.id}
            onDone={() => openApplication(route.id)}
            onCancel={() => openApplication(route.id)}
          />
        ) : route.name === 'new-instance' ? (
          <InstanceFormPage
            client={client}
            applicationId={route.id}
            initialServiceId={route.serviceId}
            canManageServices={canManageServices}
            onDone={() => openApplication(route.id)}
            onCancel={() => openApplication(route.id)}
          />
        ) : selectedId ? (
          <ApplicationDetailPage
            client={client}
            id={selectedId}
            neoidUrl={neoidUrl}
            canManageApplications={canManageApplications}
            canReadServices={canReadServices}
            canManageServices={canManageServices}
          />
        ) : (
          <ApplicationsPage
            client={client}
            neoidUrl={neoidUrl}
            canManage={canManageApplications}
          />
        )}
      </AppShell>
    </>
  );
}
