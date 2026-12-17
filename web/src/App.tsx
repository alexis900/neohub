import { useState } from 'react';
import type { ApiClient } from './api/types.js';
import { SessionGate } from './auth/SessionGate.js';
import { I18nProvider } from './i18n.js';
import { ThemeProvider } from './theme/ThemeProvider.js';

export function App({
  client,
  neoidUrl = 'http://localhost:4173',
}: {
  client: ApiClient;
  neoidUrl?: string;
}) {
  const [locale, setLocale] = useState(() =>
    typeof window === 'undefined' ? 'es' : window.localStorage.getItem('neohub.locale') ?? 'es',
  );

  function changeLocale(next: string) {
    setLocale(next);
    if (typeof window !== 'undefined') {
      window.localStorage.setItem('neohub.locale', next);
    }
  }

  return (
    <I18nProvider locale={locale}>
      <ThemeProvider>
        <SessionGate
          client={client}
          neoidUrl={neoidUrl}
          locale={locale}
          onLocale={changeLocale}
        />
      </ThemeProvider>
    </I18nProvider>
  );
}
