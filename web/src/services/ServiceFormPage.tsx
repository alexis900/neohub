import { useState, type FormEvent } from 'react';
import {
  Alert,
  Button,
  Card,
  Checkbox,
  FormActions,
  PageHeader,
  SelectField,
  Stack,
  TextAreaField,
  TextField,
} from '@neoui/react';
import type { ApiClient, Capability, ServiceKind } from '../api/types.js';
import { useI18n } from '../i18n.js';

const KINDS: ServiceKind[] = ['api', 'web', 'worker', 'oidc', 'proxy'];
const CAPABILITIES: Capability[] = ['health', 'meta', 'openapi', 'catalog'];

export function ServiceFormPage({
  client,
  applicationId,
  onDone,
  onCancel,
}: {
  client: Pick<ApiClient, 'createService'>;
  applicationId: string;
  onDone: () => void;
  onCancel: () => void;
}) {
  const { t } = useI18n();
  const [key, setKey] = useState('');
  const [kind, setKind] = useState<ServiceKind>('api');
  const [name, setName] = useState('');
  const [description, setDescription] = useState('');
  const [capabilities, setCapabilities] = useState<Capability[]>(['health']);
  const [submitting, setSubmitting] = useState(false);
  const [error, setError] = useState(false);

  function toggleCapability(capability: Capability, checked: boolean) {
    setCapabilities((current) =>
      checked
        ? current.includes(capability)
          ? current
          : [...current, capability]
        : current.filter((item) => item !== capability),
    );
  }

  async function submit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    if (submitting) return;
    setSubmitting(true);
    setError(false);
    try {
      await client.createService({
        application_id: applicationId,
        key,
        kind,
        name,
        description: description.trim() || undefined,
        capabilities,
      });
      onDone();
    } catch {
      setError(true);
    } finally {
      setSubmitting(false);
    }
  }

  return (
    <Stack gap={4}>
      <PageHeader
        title={t('service-form.title')}
        description={t('service-form.description')}
        actions={<a href={`#/applications/${applicationId}`}>{t('action.back')}</a>}
      />
      <Card>
        <form onSubmit={(event) => void submit(event)} noValidate={false}>
          <Stack gap={4}>
            {error ? (
              <Alert tone="error" title={t('service-form.error.title')}>
                {t('service-form.error')}
              </Alert>
            ) : null}
            <TextField
              label={t('service-form.key')}
              hint={t('service-form.key.hint')}
              value={key}
              onChange={(event) => setKey(event.target.value)}
              required
              autoComplete="off"
            />
            <SelectField
              label={t('service-form.kind')}
              value={kind}
              onChange={(event) => setKind(event.target.value as ServiceKind)}
              required
            >
              {KINDS.map((value) => (
                <option key={value} value={value}>
                  {t(`service.kind.${value}`)}
                </option>
              ))}
            </SelectField>
            <TextField
              label={t('service-form.name')}
              value={name}
              onChange={(event) => setName(event.target.value)}
              required
              autoComplete="off"
            />
            <TextAreaField
              label={t('service-form.description-field')}
              value={description}
              onChange={(event) => setDescription(event.target.value)}
              rows={3}
            />
            <fieldset className="neohub-fieldset">
              <legend>{t('service-form.capabilities')}</legend>
              <Stack gap={2}>
                {CAPABILITIES.map((capability) => (
                  <Checkbox
                    key={capability}
                    label={t(`capability.${capability}`)}
                    checked={capabilities.includes(capability)}
                    onChange={(event) =>
                      toggleCapability(capability, event.target.checked)
                    }
                  />
                ))}
              </Stack>
            </fieldset>
            <FormActions>
              <Button
                type="submit"
                loading={submitting}
                loadingLabel={t('service-form.pending')}
              >
                {t('service-form.submit')}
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
