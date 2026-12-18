import { useEffect, useState, type FormEvent } from 'react';
import {
  Alert,
  Button,
  Card,
  FormActions,
  LoadingState,
  PageHeader,
  SelectField,
  Stack,
  TextAreaField,
  TextField,
} from '@neoui/react';
import type { ApiClient, ApplicationDetail, ApplicationStatus } from '../api/types.js';
import { useI18n } from '../i18n.js';
import { applicationErrorKey } from './errors.js';

const STORED_STATUSES: Array<Exclude<ApplicationStatus, 'installed'>> = [
  'draft',
  'available',
  'retired',
  'hidden',
];

type FormState = {
  slug: string;
  name: string;
  summary: string;
  description_md: string;
  status: Exclude<ApplicationStatus, 'installed'>;
  homepage_url: string;
  docs_url: string;
  icon_url: string;
  neoid_application_slug: string;
  distribution_package: string;
  labels: string;
};

const EMPTY_FORM: FormState = {
  slug: '',
  name: '',
  summary: '',
  description_md: '',
  status: 'draft',
  homepage_url: '',
  docs_url: '',
  icon_url: '',
  neoid_application_slug: '',
  distribution_package: '',
  labels: '',
};

function fromDetail(detail: ApplicationDetail): FormState {
  return {
    slug: detail.slug,
    name: detail.name,
    summary: detail.summary,
    description_md: detail.description_md,
    status: detail.status === 'installed' ? 'available' : detail.status,
    homepage_url: detail.homepage_url ?? '',
    docs_url: detail.docs_url ?? '',
    icon_url: detail.icon_url ?? '',
    neoid_application_slug: detail.neoid_application_slug ?? '',
    distribution_package: detail.distribution_package ?? '',
    labels: detail.labels.join(', '),
  };
}

function parseLabels(value: string): string[] {
  return value
    .split(',')
    .map((label) => label.trim())
    .filter((label) => label.length > 0);
}

export function ApplicationFormPage({
  client,
  applicationId,
  onDone,
  onCancel,
}: {
  client: Pick<ApiClient, 'getApplication' | 'createApplication' | 'updateApplication'>;
  /** Absent for creation; present for editing. */
  applicationId?: string;
  onDone: (id: string) => void;
  onCancel: () => void;
}) {
  const { t } = useI18n();
  const editing = Boolean(applicationId);
  const [form, setForm] = useState<FormState>(EMPTY_FORM);
  const [revision, setRevision] = useState<string | null>(null);
  const [loading, setLoading] = useState(editing);
  const [loadError, setLoadError] = useState(false);
  const [reload, setReload] = useState(0);
  const [submitting, setSubmitting] = useState(false);
  const [errorKey, setErrorKey] = useState<string | null>(null);

  useEffect(() => {
    if (!applicationId) return;
    let active = true;
    setLoading(true);
    setLoadError(false);
    client
      .getApplication(applicationId)
      .then((detail) => {
        if (!active) return;
        setForm(fromDetail(detail));
        setRevision(detail.revision ?? null);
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

  function update<K extends keyof FormState>(field: K, value: FormState[K]) {
    setForm((current) => ({ ...current, [field]: value }));
  }

  async function submit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    if (submitting) return;
    setSubmitting(true);
    setErrorKey(null);
    const payload = {
      name: form.name,
      summary: form.summary,
      description_md: form.description_md,
      status: form.status,
      homepage_url: form.homepage_url,
      docs_url: form.docs_url,
      icon_url: form.icon_url,
      neoid_application_slug: form.neoid_application_slug,
      distribution_package: form.distribution_package,
      labels: parseLabels(form.labels),
    };
    try {
      if (applicationId) {
        await client.updateApplication(applicationId, revision ?? '', payload);
        onDone(applicationId);
      } else {
        const created = await client.createApplication({
          slug: form.slug,
          ...payload,
        });
        onDone(created.id);
      }
    } catch (error) {
      setErrorKey(applicationErrorKey(error, 'form'));
    } finally {
      setSubmitting(false);
    }
  }

  const backHref = applicationId
    ? `#/applications/${encodeURIComponent(applicationId)}`
    : '#/';
  const header = (
    <PageHeader
      title={t(editing ? 'application-form.edit-title' : 'application-form.create-title')}
      description={t(
        editing
          ? 'application-form.edit-description'
          : 'application-form.create-description',
      )}
      actions={
        <a href={backHref}>
          {t(editing ? 'application-form.back-edit' : 'application-form.back-create')}
        </a>
      }
    />
  );

  if (loading) {
    return (
      <Stack gap={4}>
        {header}
        <LoadingState label={t('application-form.loading')} />
      </Stack>
    );
  }
  if (editing && (loadError || !revision)) {
    return (
      <Stack gap={4}>
        {header}
        <Alert tone="error" title={t('application-form.load-error.title')}>
          {t('application-form.load-error')}
        </Alert>
        <div>
          <Button variant="secondary" onClick={() => setReload((value) => value + 1)}>
            {t('services.retry')}
          </Button>
        </div>
      </Stack>
    );
  }

  return (
    <Stack gap={4}>
      {header}
      <Card>
        <form onSubmit={(event) => void submit(event)}>
          <Stack gap={4}>
            {errorKey ? (
              <Alert tone="error" title={t('application-form.error.title')}>
                {t(errorKey)}
              </Alert>
            ) : null}
            <TextField
              label={t('application-form.slug')}
              hint={t(
                editing ? 'application-form.slug-immutable' : 'application-form.slug.hint',
              )}
              value={form.slug}
              onChange={(event) => update('slug', event.target.value)}
              readOnly={editing}
              required
              autoComplete="off"
            />
            <TextField
              label={t('application-form.name')}
              value={form.name}
              onChange={(event) => update('name', event.target.value)}
              required
              autoComplete="off"
            />
            <TextField
              label={t('application-form.summary')}
              value={form.summary}
              onChange={(event) => update('summary', event.target.value)}
              autoComplete="off"
            />
            <TextAreaField
              label={t('application-form.description')}
              value={form.description_md}
              onChange={(event) => update('description_md', event.target.value)}
              rows={4}
            />
            <SelectField
              label={t('application-form.status')}
              value={form.status}
              onChange={(event) =>
                update('status', event.target.value as FormState['status'])
              }
              required
            >
              {STORED_STATUSES.map((status) => (
                <option key={status} value={status}>
                  {t(`status.${status}`)}
                </option>
              ))}
            </SelectField>
            <TextField
              label={t('application-form.homepage')}
              type="url"
              value={form.homepage_url}
              onChange={(event) => update('homepage_url', event.target.value)}
              autoComplete="off"
            />
            <TextField
              label={t('application-form.docs')}
              type="url"
              value={form.docs_url}
              onChange={(event) => update('docs_url', event.target.value)}
              autoComplete="off"
            />
            <TextField
              label={t('application-form.icon')}
              type="url"
              value={form.icon_url}
              onChange={(event) => update('icon_url', event.target.value)}
              autoComplete="off"
            />
            <TextField
              label={t('application-form.neoid-application')}
              value={form.neoid_application_slug}
              onChange={(event) => update('neoid_application_slug', event.target.value)}
              autoComplete="off"
            />
            <TextField
              label={t('application-form.distribution')}
              value={form.distribution_package}
              onChange={(event) => update('distribution_package', event.target.value)}
              autoComplete="off"
            />
            <TextField
              label={t('application-form.labels')}
              hint={t('application-form.labels.hint')}
              value={form.labels}
              onChange={(event) => update('labels', event.target.value)}
              autoComplete="off"
            />
            <FormActions>
              <Button
                type="submit"
                loading={submitting}
                loadingLabel={t('application-form.pending')}
              >
                {t(
                  editing
                    ? 'application-form.submit-edit'
                    : 'application-form.submit-create',
                )}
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
