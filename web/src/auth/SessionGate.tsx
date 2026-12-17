import { useEffect, useState } from 'react';
import { AuthLayout, LoadingState } from '@neoui/react';
import { ApiError } from '../api/types.js';
import type { ApiClient, Session } from '../api/types.js';
import { useI18n } from '../i18n.js';
import { Workspace } from '../layout/Workspace.js';
import { LoginScreen } from './LoginScreen.js';

export function SessionGate({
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
  const [status, setStatus] = useState<'loading' | 'ready' | 'unauthenticated' | 'error'>('loading');

  useEffect(() => {
    let active = true;
    client
      .getSession()
      .then((result) => {
        if (!active) return;
        setSession(result);
        setStatus('ready');
      })
      .catch((error) => {
        if (!active) return;
        setStatus(error instanceof ApiError && error.status === 401 ? 'unauthenticated' : 'error');
      });
    return () => {
      active = false;
    };
  }, [client]);

  if (status === 'loading') {
    return (
      <AuthLayout>
        <LoadingState label={t('app.session.loading')} />
      </AuthLayout>
    );
  }
  if (status === 'ready' && session) {
    return (
      <Workspace
        client={client}
        session={session}
        neoidUrl={neoidUrl}
        locale={locale}
        onLocale={onLocale}
      />
    );
  }
  return (
    <LoginScreen
      locale={locale}
      onLocale={onLocale}
      showError={status === 'error'}
    />
  );
}
