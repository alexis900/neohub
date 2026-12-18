import { useEffect, useState, type FormEvent } from 'react';
import {
  Alert,
  Button,
  Card,
  EmptyState,
  FormActions,
  LoadingState,
  PageHeader,
  SelectField,
  Stack,
  TextField,
} from '@neoui/react';
import type { ApiClient, ApplicationDetail, Service } from '../api/types.js';
import { useI18n } from '../i18n.js';

export function InstanceFormPage({
  client,
  applicationId,
  initialServiceId,
  canManageServices = false,
  onDone,
  onCancel,
}: {
  client: Pick<ApiClient, 'getApplication' | 'listServices' | 'createInstance'>;
  applicationId: string;
  initialServiceId?: string | null;
  canManageServices?: boolean;
  onDone: () => void;
  onCancel: () => void;
}) {
  const { t } = useI18n();
  const [detail, setDetail] = useState<ApplicationDetail | null>(null);
  const [services, setServices] = useState<Service[] | null>(null);
  const [loading, setLoading] = useState(true);
  const [loadError, setLoadError] = useState(false);
  const [reload, setReload] = useState(0);
  const [serviceId, setServiceId] = useState(initialServiceId ?? '');
  const [installationId, setInstallationId] = useState('');
  const [baseUrl, setBaseUrl] = useState('');
  const [status, setStatus] = useState<'active' | 'retired'>('active');
  const [version, setVersion] = useState('');
  const [submitting, setSubmitting] = useState(false);
  const [error, setError] = useState(false);

  useEffect(() => {
    let active = true;
    setLoading(true);
    setLoadError(false);
    Promise.all([
      client.getApplication(applicationId),
      client.listServices({ application_id: applicationId, limit: 100 }),
    ])
      .then(([loadedDetail, loadedServices]) => {
        if (!active) return;
        setDetail(loadedDetail);
        setServices(loadedServices.items);
        setServiceId((current) => current || loadedServices.items[0]?.id || '');
        setLoading(false);
      })
      .catch(() => {
        if (!active) return;
        setLoadError(true);
        setLoading(false);
      });
    return () => {
      active = false;
    };
  }, [client, applicationId, reload]);

  async function submit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    if (submitting) return;
    setSubmitting(true);
    setError(false);
    try {
      await client.createInstance({
        service_id: serviceId,
        installation_id: installationId,
        base_url: baseUrl,
        status,
        version_detected: version.trim() || undefined,
      });
      onDone();
    } catch {
      setError(true);
    } finally {
      setSubmitting(false);
    }
  }

  const backLink = <a href={`#/applications/${applicationId}`}>{t('action.back')}</a>;
  const header = (
    <PageHeader
      title={t('instance-form.title')}
      description={t('instance-form.description')}
      actions={backLink}
    />
  );

  if (loading) {
    return (
      <Stack gap={4}>
        {header}
        <LoadingState label={t('instance-form.loading')} />
      </Stack>
    );
  }
  if (loadError || !detail || !services) {
    return (
      <Stack gap={4}>
        {header}
        <Alert tone="error" title={t('instance-form.load-error.title')}>
          {t('instance-form.load-error')}
        </Alert>
        <div>
          <Button variant="secondary" onClick={() => setReload((value) => value + 1)}>
            {t('services.retry')}
          </Button>
        </div>
      </Stack>
    );
  }
  if (services.length === 0) {
    return (
      <Stack gap={4}>
        {header}
        <Card>
          <EmptyState
            title={t('instance-form.no-services')}
            description={t('instance-form.no-services.description')}
            action={
              canManageServices ? (
                <a href={`#/applications/${applicationId}/services/new`}>
                  {t('services.create')}
                </a>
              ) : (
                backLink
              )
            }
          />
        </Card>
      </Stack>
    );
  }
  if (detail.installations.length === 0) {
    return (
      <Stack gap={4}>
        {header}
        <Card>
          <EmptyState
            title={t('instance-form.no-installations')}
            description={t('instance-form.no-installations.description')}
            action={backLink}
          />
        </Card>
      </Stack>
    );
  }

  return (
    <Stack gap={4}>
      {header}
      <Card>
        <form onSubmit={(event) => void submit(event)}>
          <Stack gap={4}>
            {error ? (
              <Alert tone="error" title={t('instance-form.error.title')}>
                {t('instance-form.error')}
              </Alert>
            ) : null}
            <SelectField
              label={t('instance-form.service')}
              value={serviceId}
              onChange={(event) => setServiceId(event.target.value)}
              required
            >
              <option value="" disabled>
                {t('instance-form.service.placeholder')}
              </option>
              {services.map((service) => (
                <option key={service.id} value={service.id}>
                  {service.name} ({service.key})
                </option>
              ))}
            </SelectField>
            <SelectField
              label={t('instance-form.installation')}
              value={installationId}
              onChange={(event) => setInstallationId(event.target.value)}
              required
            >
              <option value="" disabled>
                {t('instance-form.installation.placeholder')}
              </option>
              {detail.installations.map((installation) => (
                <option key={installation.id} value={installation.id}>
                  {installation.environment_name} ({installation.environment_key}) —{' '}
                  {installation.base_url}
                </option>
              ))}
            </SelectField>
            <TextField
              label={t('instance-form.base-url')}
              hint={t('instance-form.base-url.hint')}
              type="url"
              value={baseUrl}
              onChange={(event) => setBaseUrl(event.target.value)}
              required
              autoComplete="off"
            />
            <SelectField
              label={t('instance-form.status')}
              value={status}
              onChange={(event) => setStatus(event.target.value as 'active' | 'retired')}
            >
              <option value="active">{t('installation.status.active')}</option>
              <option value="retired">{t('installation.status.retired')}</option>
            </SelectField>
            <TextField
              label={t('instance-form.version')}
              value={version}
              onChange={(event) => setVersion(event.target.value)}
              autoComplete="off"
            />
            <FormActions>
              <Button
                type="submit"
                loading={submitting}
                loadingLabel={t('instance-form.pending')}
              >
                {t('instance-form.submit')}
              </Button>
              <Button variant="secondary" onClick={onCancel}>
                {t('action.cancel')}
              </Button>
            </FormActions>
          </Stack>
        </form>
      </Card>
    </Stack>
  );
}
