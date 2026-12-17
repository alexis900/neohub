import { createContext, useContext, useEffect, type ReactNode } from 'react';
import { en } from './locales/en.js';
import { es } from './locales/es.js';

type Context = { locale: string; t: (source: string) => string };

const I18nContext = createContext<Context>({ locale: 'es', t: (source) => source });

export function I18nProvider({
  locale,
  children,
}: {
  locale: string;
  children: ReactNode;
}) {
  const resolved = locale.startsWith('en') ? 'en' : 'es';
  const catalog = resolved === 'en' ? en : es;
  const t = (source: string) => catalog[source] ?? source;
  useEffect(() => {
    document.documentElement.lang = resolved;
  }, [resolved]);
  return <I18nContext.Provider value={{ locale: resolved, t }}>{children}</I18nContext.Provider>;
}

export function useI18n() {
  return useContext(I18nContext);
}

export const LOCALES = ['es', 'en'] as const;
