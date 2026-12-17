import { Button } from '@neoui/react';
import { LOCALES, useI18n } from '../i18n.js';

export function LocaleSwitch({
  locale,
  onLocale,
}: {
  locale: string;
  onLocale: (locale: string) => void;
}) {
  const { t } = useI18n();
  return (
    <span className="neohub-locale">
      {LOCALES.map((value) => (
        <Button
          key={value}
          size="sm"
          variant={locale.startsWith(value) ? 'secondary' : 'tertiary'}
          aria-pressed={locale.startsWith(value)}
          aria-label={t(`app.language.${value}`)}
          onClick={() => onLocale(value)}
        >
          {value.toUpperCase()}
        </Button>
      ))}
    </span>
  );
}
