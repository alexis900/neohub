import { useEffect } from 'react';
import { AppShell, SkipLink } from '@neoui/react';
import type { ApiClient, Session } from '../api/types.js';
import { applicationIdFromHash } from '../app/routing.js';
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
  const selectedId = applicationIdFromHash(hash);

  useEffect(() => {
    document.title = t('app.name');
  }, [t]);

  return (
    <>
      <SkipLink>{t('app.skip-link')}</SkipLink>
      <AppShell
        openNavigationLabel={t('app.open-navigation')}
        closeNavigationLabel={t('app.close-navigation')}
        header={
          <WorkspaceHeader
            session={session}
            locale={locale}
            onLocale={onLocale}
          />
        }
        sidebar={<WorkspaceSidebar selectedId={selectedId} />}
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
