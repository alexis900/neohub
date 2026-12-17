import { ThemeToggle } from '@neoui/react';
import { useI18n } from '../i18n.js';

export function ThemeSwitch({ size = 'md' }: { size?: 'sm' | 'md' | 'lg' }) {
  const { t } = useI18n();
  return (
    <ThemeToggle
      size={size}
      labelToDark={t('theme.toDark')}
      labelToLight={t('theme.toLight')}
    />
  );
}
