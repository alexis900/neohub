import {
  Alert,
  Badge,
  Button,
  Card,
  EmptyState,
  LoadingState,
  Stack,
  Table,
  Tag,
  type TableColumn,
} from '@neoui/react';
import type { Service, ServiceInstance } from '../api/types.js';
import { useI18n } from '../i18n.js';
import { InstallationStatusBadge } from './StatusBadge.js';

function ExternalLink({ href, children }: { href: string; children: string }) {
  const { t } = useI18n();
  return (
    <a href={href} target="_blank" rel="noopener noreferrer">
      {children}
      <span className="neo-visually-hidden"> {t('common.opens-new-tab')}</span>
    </a>
  );
}

export function ServicesSection({
  applicationId,
  services,
  instances,
  loading,
  error,
  canRead,
  canManage,
  onRetry,
}: {
  applicationId: string;
  services: Service[] | null;
  instances: ServiceInstance[] | null;
  loading: boolean;
  error: boolean;
  canRead: boolean;
  canManage: boolean;
  onRetry?: () => void;
}) {
  const { t } = useI18n();
  const instanceColumns: TableColumn<ServiceInstance>[] = [
    {
      key: 'environment',
      header: t('instances.environment'),
      render: (instance) => (
        <span>
          {instance.environment_name} (<code>{instance.environment_key}</code>)
        </span>
      ),
    },
    {
      key: 'base-url',
      header: t('instances.base-url'),
      render: (instance) => (
        <ExternalLink href={instance.base_url}>{instance.base_url}</ExternalLink>
      ),
    },
    {
      key: 'status',
      header: t('instances.status'),
      render: (instance) => <InstallationStatusBadge status={instance.status} />,
    },
    {
      key: 'version',
      header: t('instances.version'),
      render: (instance) => instance.version_detected ?? t('detail.no-value'),
    },
    {
      key: 'labels',
      header: t('instances.labels'),
      render: (instance) =>
        instance.labels.length > 0 ? (
          <span className="neo-inline-tags">
            {instance.labels.map((label) => (
              <Tag key={label}>{label}</Tag>
            ))}
          </span>
        ) : (
          t('detail.no-value')
        ),
    },
  ];

  const createServiceLink = canManage ? (
    <a href={`#/applications/${applicationId}/services/new`}>{t('services.create')}</a>
  ) : null;
  const createInstanceHref = (serviceId: string) =>
    `#/applications/${applicationId}/instances/new?service=${encodeURIComponent(serviceId)}`;

  return (
    <Card aria-labelledby="application-services-title">
      <div className="neohub-section-header">
        <h2 id="application-services-title">{t('detail.section.services')}</h2>
        {canRead && !loading && !error && services && services.length > 0
          ? createServiceLink
          : null}
      </div>
      {!canRead ? (
        <Alert tone="info">{t('services.permission')}</Alert>
      ) : loading ? (
        <LoadingState label={t('services.loading')} />
      ) : error ? (
        <Stack gap={3}>
          <Alert tone="error" title={t('services.error.title')}>
            {t('services.error.description')}
          </Alert>
          {onRetry ? (
            <div>
              <Button variant="secondary" onClick={onRetry}>
                {t('services.retry')}
              </Button>
            </div>
          ) : null}
        </Stack>
      ) : !services || services.length === 0 ? (
        <EmptyState
          title={t('services.empty.title')}
          description={t('services.empty.description')}
          action={createServiceLink}
        />
      ) : (
        <Stack gap={4}>
          {services.map((service) => {
            const serviceInstances = (instances ?? []).filter(
              (instance) => instance.service_id === service.id,
            );
            return (
              <section
                key={service.id}
                className="neohub-service"
                aria-labelledby={`service-${service.id}-title`}
              >
                <div className="neohub-service__header">
                  <div>
                    <h3 id={`service-${service.id}-title`}>{service.name}</h3>
                    <p className="neohub-service__key">
                      <code>{service.key}</code>
                    </p>
                  </div>
                  <div className="neo-inline-tags">
                    <Badge tone="info">{t(`service.kind.${service.kind}`)}</Badge>
                    {service.capabilities.map((capability) => (
                      <Tag key={capability}>{t(`capability.${capability}`)}</Tag>
                    ))}
                  </div>
                </div>
                {service.description ? (
                  <p className="neohub-service__description">{service.description}</p>
                ) : null}
                {serviceInstances.length > 0 ? (
                  <>
                    <Table
                      rows={serviceInstances}
                      columns={instanceColumns}
                      getRowId={(instance) => instance.id}
                      caption={t('instances.caption')}
                    />
                    {canManage ? (
                      <div className="neohub-service__actions">
                        <a href={createInstanceHref(service.id)}>{t('instances.create')}</a>
                      </div>
                    ) : null}
                  </>
                ) : (
                  <EmptyState
                    title={t('instances.empty.title')}
                    description={t('instances.empty.description')}
                    action={
                      canManage ? (
                        <a href={createInstanceHref(service.id)}>{t('instances.create')}</a>
                      ) : null
                    }
                  />
                )}
              </section>
            );
          })}
        </Stack>
      )}
    </Card>
  );
}
