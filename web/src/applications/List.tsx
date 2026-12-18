import { useEffect, useState, type FormEvent } from 'react';
import {
  Alert,
  Button,
  DataTable,
  EmptyState,
  PageHeader,
  SearchField,
  SelectField,
  Stack,
  Table,
  Tag,
  TextField,
  type TableColumn,
} from '@neoui/react';
import type { ApiClient, Application, ApplicationFilters, Page } from '../api/types.js';
import { useI18n } from '../i18n.js';
import { neoidConsoleUrl } from './links.js';
import { StatusBadge } from './StatusBadge.js';

const STATUSES = ['draft', 'available', 'installed', 'retired', 'hidden'] as const;

export type ListState = {
  items: Application[] | null;
  nextCursor: string | null;
  loading: boolean;
  loadingMore: boolean;
  error: boolean;
};

export function ApplicationsTable({
  items,
  nextCursor,
  loading,
  loadingMore,
  error,
  neoidUrl,
  onRetry,
  onLoadMore,
}: ListState & {
  neoidUrl: string;
  onRetry?: () => void;
  onLoadMore?: () => void;
}) {
  const { t } = useI18n();
  const columns: TableColumn<Application>[] = [
    {
      key: 'name',
      header: t('applications.table.name'),
      render: (application) => (
        <a href={`#/applications/${application.id}`}>{application.name}</a>
      ),
    },
    {
      key: 'slug',
      header: t('applications.table.slug'),
      render: (application) => <code>{application.slug}</code>,
    },
    {
      key: 'summary',
      header: t('applications.table.summary'),
      render: (application) => application.summary || t('detail.no-value'),
    },
    {
      key: 'status',
      header: t('applications.table.status'),
      render: (application) => <StatusBadge status={application.status} />,
    },
    {
      key: 'labels',
      header: t('applications.table.labels'),
      render: (application) =>
        application.labels.length > 0 ? (
          <span className="neo-inline-tags">
            {application.labels.map((label) => (
              <Tag key={label}>{label}</Tag>
            ))}
          </span>
        ) : (
          t('detail.no-value')
        ),
    },
    {
      key: 'neoid',
      header: t('applications.table.neoid'),
      render: (application) =>
        application.neoid_application_slug ? (
          <a
            href={neoidConsoleUrl(neoidUrl)}
            target="_blank"
            rel="noopener noreferrer"
          >
            {t('detail.links.neoid-application')}
            <span className="neo-visually-hidden"> {t('common.opens-new-tab')}</span>
          </a>
        ) : (
          t('detail.no-value')
        ),
    },
  ];

  const loadingLabel = loadingMore ? t('applications.loading-more') : t('applications.loading');
  return (
    <DataTable
      loading={loading}
      loadingLabel={loadingLabel}
      error={
        error ? (
          <Stack gap={3}>
            <Alert tone="error" title={t('applications.error.title')}>
              {t('applications.error.description')}
            </Alert>
            {onRetry ? (
              <Button variant="secondary" onClick={onRetry}>
                {t('applications.error.retry')}
              </Button>
            ) : null}
          </Stack>
        ) : undefined
      }
      empty={
        items && items.length === 0 ? (
          <EmptyState
            title={t('applications.empty.title')}
            description={t('applications.empty.description')}
          />
        ) : undefined
      }
      pagination={
        nextCursor && onLoadMore ? (
          <Button variant="secondary" loading={loadingMore} onClick={onLoadMore}>
            {t('applications.load-more')}
          </Button>
        ) : undefined
      }
    >
      <Table
        rows={items ?? []}
        columns={columns}
        getRowId={(application) => application.id}
        caption={t('applications.table.caption')}
      />
    </DataTable>
  );
}

export function ApplicationsPage({
  client,
  neoidUrl,
  canManage = false,
  initialPage,
}: {
  client: Pick<ApiClient, 'listApplications'>;
  neoidUrl: string;
  canManage?: boolean;
  /** Optional preloaded page for server rendering and tests. */
  initialPage?: Page<Application>;
}) {
  const { t } = useI18n();
  const [draft, setDraft] = useState({ q: '', status: '', label: '' });
  const [filters, setFilters] = useState<ApplicationFilters>({});
  const [state, setState] = useState<ListState>({
    items: initialPage?.items ?? null,
    nextCursor: initialPage?.next_cursor ?? null,
    loading: !initialPage,
    loadingMore: false,
    error: false,
  });
  const [reload, setReload] = useState(0);

  useEffect(() => {
    if (initialPage) return;
    let active = true;
    setState((current) => ({ ...current, loading: true, error: false, items: null }));
    client
      .listApplications({ ...filters, limit: 50 })
      .then((page) => {
        if (!active) return;
        setState({
          items: page.items,
          nextCursor: page.next_cursor,
          loading: false,
          loadingMore: false,
          error: false,
        });
      })
      .catch(() => {
        if (!active) return;
        setState({
          items: null,
          nextCursor: null,
          loading: false,
          loadingMore: false,
          error: true,
        });
      });
    return () => {
      active = false;
    };
  }, [client, filters, reload, initialPage]);

  function applyFilters(event: FormEvent) {
    event.preventDefault();
    setFilters({
      q: draft.q.trim() || undefined,
      status: draft.status || undefined,
      label: draft.label.trim() || undefined,
    });
  }

  function clearFilters() {
    setDraft({ q: '', status: '', label: '' });
    setFilters({});
  }

  async function loadMore() {
    if (!state.nextCursor) return;
    setState((current) => ({ ...current, loadingMore: true }));
    try {
      const page = await client.listApplications({
        ...filters,
        limit: 50,
        cursor: state.nextCursor,
      });
      setState((current) => ({
        ...current,
        items: [...(current.items ?? []), ...page.items],
        nextCursor: page.next_cursor,
        loadingMore: false,
      }));
    } catch {
      setState((current) => ({ ...current, loadingMore: false, error: true }));
    }
  }

  return (
    <Stack gap={6}>
      <PageHeader
        title={t('applications.title')}
        description={t('applications.description')}
        actions={
          canManage ? (
            <a href="#/applications/new">{t('applications.new')}</a>
          ) : undefined
        }
      />
      <form className="neo-search" onSubmit={applyFilters}>
        <Stack gap={2}>
          <div className="neo-filter-grid">
            <SearchField
              label={t('applications.search.label')}
              placeholder={t('applications.search.placeholder')}
              value={draft.q}
              onChange={(event) =>
                setDraft((current) => ({ ...current, q: event.target.value }))
              }
            />
            <SelectField
              label={t('applications.status.label')}
              value={draft.status}
              onChange={(event) =>
                setDraft((current) => ({ ...current, status: event.target.value }))
              }
            >
              <option value="">{t('applications.status.all')}</option>
              {STATUSES.map((status) => (
                <option key={status} value={status}>
                  {t(`status.${status}`)}
                </option>
              ))}
            </SelectField>
            <TextField
              label={t('applications.label.label')}
              placeholder={t('applications.label.placeholder')}
              value={draft.label}
              onChange={(event) =>
                setDraft((current) => ({ ...current, label: event.target.value }))
              }
            />
          </div>
          <div className="neo-filter-actions">
            <Button type="submit">{t('applications.filter.apply')}</Button>
            <Button variant="tertiary" onClick={clearFilters}>
              {t('applications.filter.clear')}
            </Button>
          </div>
        </Stack>
      </form>
      <ApplicationsTable
        {...state}
        neoidUrl={neoidUrl}
        onRetry={() => setReload((value) => value + 1)}
        onLoadMore={loadMore}
      />
    </Stack>
  );
}
