import { useEffect, useState } from 'react';
import {
  Alert,
  Breadcrumb,
  Button,
  Card,
  ConfirmDialog,
  DescriptionList,
  EmptyState,
  LoadingState,
  PageHeader,
  Stack,
  Table,
  Tag,
  type TableColumn,
} from '@neoui/react';
import type {
  ApiClient,
  ApplicationDetail,
  Installation,
  Release,
  Service,
  ServiceInstance,
} from '../api/types.js';
import { useI18n } from '../i18n.js';
import { applicationErrorKey } from './errors.js';
import { neoidConsoleUrl } from './links.js';
import { ServicesSection } from './ServicesSection.js';
import { InstallationStatusBadge, StatusBadge } from './StatusBadge.js';

export type DetailState = {
  detail: ApplicationDetail | null;
  loading: boolean;
  error: boolean;
};

function formatDate(value: string, locale: string): string {
  const date = new Date(value);
  if (Number.isNaN(date.getTime())) return value;
  return new Intl.DateTimeFormat(locale, {
    dateStyle: 'medium',
    timeStyle: 'short',
  }).format(date);
}

function ExternalLink({ href, children }: { href: string; children: string }) {
  const { t } = useI18n();
  return (
    <a href={href} target="_blank" rel="noopener noreferrer">
      {children}
      <span className="neo-visually-hidden"> {t('common.opens-new-tab')}</span>
    </a>
  );
}

function ReleaseNotesLink({ href }: { href: string }) {
  const { t } = useI18n();
  return <ExternalLink href={href}>{t('releases.notes-link')}</ExternalLink>;
}

export function ApplicationDetailView({
  detail,
  loading,
  error,
  neoidUrl,
  onRetry,
  services = [],
  instances = [],
  servicesLoading = false,
  servicesError = false,
  canReadServices = true,
  canManageServices = false,
  onRetryServices,
  canManageApplications = false,
  onDelete,
}: DetailState & {
  neoidUrl: string;
  onRetry?: () => void;
  services?: Service[] | null;
  instances?: ServiceInstance[] | null;
  servicesLoading?: boolean;
  servicesError?: boolean;
  canReadServices?: boolean;
  canManageServices?: boolean;
  onRetryServices?: () => void;
  canManageApplications?: boolean;
  onDelete?: () => void;
}) {
  const { t, locale } = useI18n();
  if (loading && !detail) {
    return <LoadingState label={t('detail.loading')} />;
  }
  if (error || !detail) {
    return (
      <Stack gap={4}>
        <Breadcrumb
          label={t('detail.breadcrumb')}
          items={[
            { label: t('applications.title'), href: '#/' },
            { label: t('detail.error.title') },
          ]}
        />
        <Alert tone="error" title={t('detail.error.title')}>
          {t('detail.error.description')}
        </Alert>
        <div>
          <Button variant="secondary" onClick={onRetry}>
            {t('applications.error.retry')}
          </Button>
        </div>
        <div>
          <a href="#/">{t('detail.back')}</a>
        </div>
      </Stack>
    );
  }

  const consoleUrl = neoidConsoleUrl(neoidUrl);
  const labels =
    detail.labels.length > 0 ? (
      <span className="neo-inline-tags">
        {detail.labels.map((label) => (
          <Tag key={label}>{label}</Tag>
        ))}
      </span>
    ) : (
      t('detail.no-value')
    );

  const infoItems = [
    { term: t('detail.field.slug'), description: <code>{detail.slug}</code> },
    {
      term: t('detail.field.status'),
      description: <StatusBadge status={detail.status} />,
    },
    {
      term: t('detail.field.summary'),
      description: detail.summary || t('detail.no-value'),
    },
    {
      term: t('detail.field.description'),
      description: detail.description_md || t('detail.no-value'),
    },
    { term: t('detail.field.labels'), description: labels },
    {
      term: t('detail.field.owner'),
      description: <code>{detail.owner_organization_id}</code>,
    },
    {
      term: t('detail.field.neoid-application'),
      description: detail.neoid_application_slug ? (
        <ExternalLink href={consoleUrl}>{detail.neoid_application_slug}</ExternalLink>
      ) : (
        t('detail.no-value')
      ),
    },
    {
      term: t('detail.field.distribution'),
      description: detail.distribution_package ?? t('detail.no-value'),
    },
    {
      term: t('detail.field.homepage'),
      description: detail.homepage_url ? (
        <ExternalLink href={detail.homepage_url}>
          {t('detail.field.homepage')}
        </ExternalLink>
      ) : (
        t('detail.no-value')
      ),
    },
    {
      term: t('detail.field.docs'),
      description: detail.docs_url ? (
        <ExternalLink href={detail.docs_url}>{t('detail.links.docs')}</ExternalLink>
      ) : (
        t('detail.no-value')
      ),
    },
    {
      term: t('detail.field.updated'),
      description: formatDate(detail.updated_at, locale),
    },
  ];

  const releaseColumns: TableColumn<Release>[] = [
    {
      key: 'version',
      header: t('releases.version'),
      render: (release) => <code>{release.version}</code>,
    },
    {
      key: 'channel',
      header: t('releases.channel'),
      render: (release) => <Tag>{release.channel}</Tag>,
    },
    {
      key: 'released',
      header: t('releases.released'),
      render: (release) => formatDate(release.released_at, locale),
    },
    {
      key: 'notes',
      header: t('releases.notes'),
      render: (release) =>
        release.notes_url ? (
          <ReleaseNotesLink href={release.notes_url} />
        ) : (
          t('detail.no-value')
        ),
    },
    {
      key: 'source',
      header: t('releases.source'),
      render: (release) => release.source ?? t('detail.no-value'),
    },
  ];

  const installationColumns: TableColumn<Installation>[] = [
    {
      key: 'environment',
      header: t('installations.environment'),
      render: (installation) => (
        <span>
          {installation.environment_name} (<code>{installation.environment_key}</code>)
        </span>
      ),
    },
    {
      key: 'base-url',
      header: t('installations.base-url'),
      render: (installation) => (
        <ExternalLink href={installation.base_url}>
          {installation.base_url}
        </ExternalLink>
      ),
    },
    {
      key: 'status',
      header: t('installations.status'),
      render: (installation) => (
        <InstallationStatusBadge status={installation.status} />
      ),
    },
    {
      key: 'version',
      header: t('installations.version'),
      render: (installation) =>
        installation.installed_version ?? t('detail.no-value'),
    },
    {
      key: 'installed-at',
      header: t('installations.installed-at'),
      render: (installation) => formatDate(installation.installed_at, locale),
    },
  ];

  return (
    <Stack gap={6}>
      <Breadcrumb
        label={t('detail.breadcrumb')}
        items={[
          { label: t('applications.title'), href: '#/' },
          { label: detail.name },
        ]}
      />
      <PageHeader
        title={detail.name}
        description={detail.summary || t('detail.description')}
        actions={
          <div className="neo-detail-actions">
            <a href="#/">{t('detail.back')}</a>
            {canManageApplications ? (
              <a href={`#/applications/${detail.id}/edit`}>{t('applications.edit')}</a>
            ) : null}
            {canManageApplications && onDelete ? (
              <Button variant="tertiary" onClick={onDelete}>
                {t('applications.delete')}
              </Button>
            ) : null}
            <ExternalLink href={consoleUrl}>{t('detail.links.neoid-roles')}</ExternalLink>
          </div>
        }
      />
      <Card aria-labelledby="application-info-title">
        <h2 id="application-info-title">{t('detail.section.info')}</h2>
        <DescriptionList items={infoItems} />
      </Card>
      <Card aria-labelledby="application-releases-title">
        <h2 id="application-releases-title">{t('detail.section.releases')}</h2>
        {detail.releases.length > 0 ? (
          <Table
            rows={detail.releases}
            columns={releaseColumns}
            getRowId={(release) => release.id}
            caption={t('releases.caption')}
          />
        ) : (
          <EmptyState
            title={t('detail.section.releases')}
            description={t('releases.empty')}
          />
        )}
      </Card>
      <Card aria-labelledby="application-installations-title">
        <h2 id="application-installations-title">{t('detail.section.installations')}</h2>
        {detail.installations.length > 0 ? (
          <Table
            rows={detail.installations}
            columns={installationColumns}
            getRowId={(installation) => installation.id}
            caption={t('installations.caption')}
          />
        ) : (
          <EmptyState
            title={t('detail.section.installations')}
            description={t('installations.empty')}
          />
        )}
      </Card>
      <ServicesSection
        applicationId={detail.id}
        services={services}
        instances={instances}
        loading={servicesLoading}
        error={servicesError}
        canRead={canReadServices}
        canManage={canManageServices}
        onRetry={onRetryServices}
      />
    </Stack>
  );
}

type ServicesState = {
  services: Service[] | null;
  instances: ServiceInstance[] | null;
  loading: boolean;
  error: boolean;
};

export function ApplicationDetailPage({
  client,
  id,
  neoidUrl,
  initialDetail,
  canReadServices = true,
  canManageServices = false,
  canManageApplications = false,
}: {
  client: Pick<
    ApiClient,
    'getApplication' | 'deleteApplication' | 'listServices' | 'listInstances'
  >;
  id: string;
  neoidUrl: string;
  /** Optional preloaded detail for server rendering and tests. */
  initialDetail?: ApplicationDetail;
  canReadServices?: boolean;
  canManageServices?: boolean;
  canManageApplications?: boolean;
}) {
  const { t } = useI18n();
  const [state, setState] = useState<DetailState>({
    detail: initialDetail ?? null,
    loading: !initialDetail,
    error: false,
  });
  const [reload, setReload] = useState(0);
  const [confirmOpen, setConfirmOpen] = useState(false);
  const [deleting, setDeleting] = useState(false);
  const [deleteError, setDeleteError] = useState<string | null>(null);

  async function confirmDelete() {
    if (deleting) return;
    setDeleting(true);
    setDeleteError(null);
    try {
      await client.deleteApplication(id, state.detail?.revision ?? '');
      setConfirmOpen(false);
      window.location.hash = '#/';
    } catch (error) {
      setDeleteError(applicationErrorKey(error, 'delete'));
    } finally {
      setDeleting(false);
    }
  }
  const [servicesState, setServicesState] = useState<ServicesState>({
    services: null,
    instances: null,
    loading: canReadServices,
    error: false,
  });
  const [servicesReload, setServicesReload] = useState(0);

  useEffect(() => {
    if (initialDetail) return;
    let active = true;
    setState({ detail: null, loading: true, error: false });
    client
      .getApplication(id)
      .then((detail) => {
        if (!active) return;
        setState({ detail, loading: false, error: false });
      })
      .catch(() => {
        if (!active) return;
        setState({ detail: null, loading: false, error: true });
      });
    return () => {
      active = false;
    };
  }, [client, id, reload, initialDetail]);

  useEffect(() => {
    if (!canReadServices) {
      setServicesState({ services: null, instances: null, loading: false, error: false });
      return;
    }
    let active = true;
    setServicesState((current) => ({ ...current, loading: true, error: false }));
    Promise.all([
      client.listServices({ application_id: id, limit: 100 }),
      client.listInstances({ application_id: id, limit: 100 }),
    ])
      .then(([servicesPage, instancesPage]) => {
        if (!active) return;
        setServicesState({
          services: servicesPage.items,
          instances: instancesPage.items,
          loading: false,
          error: false,
        });
      })
      .catch(() => {
        if (!active) return;
        setServicesState({
          services: null,
          instances: null,
          loading: false,
          error: true,
        });
      });
    return () => {
      active = false;
    };
  }, [client, id, canReadServices, servicesReload]);

  return (
    <>
      <ApplicationDetailView
        {...state}
        neoidUrl={neoidUrl}
        onRetry={() => setReload((value) => value + 1)}
        services={servicesState.services}
        instances={servicesState.instances}
        servicesLoading={servicesState.loading}
        servicesError={servicesState.error}
        canReadServices={canReadServices}
        canManageServices={canManageServices}
        onRetryServices={() => setServicesReload((value) => value + 1)}
        canManageApplications={canManageApplications}
        onDelete={
          canManageApplications
            ? () => {
                setDeleteError(null);
                setConfirmOpen(true);
              }
            : undefined
        }
      />
      {canManageApplications ? (
        <ConfirmDialog
          open={confirmOpen}
          title={t('applications.delete.confirm-title')}
          closeLabel={t('action.cancel')}
          confirmLabel={t('applications.delete')}
          cancelLabel={t('action.cancel')}
          onConfirm={() => void confirmDelete()}
          onClose={() => setConfirmOpen(false)}
          pending={deleting}
          pendingLabel={t('applications.delete.pending')}
          tone="danger"
        >
          <Stack gap={3}>
            <p>{t('applications.delete.confirm-description')}</p>
            {deleteError ? (
              <Alert tone="error" title={t('application-delete.error.title')}>
                {t(deleteError)}
              </Alert>
            ) : null}
          </Stack>
        </ConfirmDialog>
      ) : null}
    </>
  );
}
