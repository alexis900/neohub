import {
  Alert,
  AuthHeader,
  AuthLayout,
  Brand,
  SignInButton,
  Stack,
} from '@neoui/react';
import { useI18n } from '../i18n.js';
import { LocaleSwitch } from '../layout/LocaleSwitch.js';
import { ThemeSwitch } from '../theme/ThemeSwitch.js';

export function LoginScreen({
  locale,
  onLocale,
  showError = false,
}: {
  locale: string;
  onLocale: (locale: string) => void;
  showError?: boolean;
}) {
  const { t } = useI18n();
  const returnTo = typeof window === 'undefined' ? '/' : window.location.pathname;
  return (
    <AuthLayout
      corner={<ThemeSwitch />}
      footer={
        <>
          <span>{t('login.hint')}</span>
          <LocaleSwitch locale={locale} onLocale={onLocale} />
        </>
      }
    >
      <Brand name={t('app.name')} />
      <AuthHeader title={t('login.title')} description={t('login.body')} />
      {showError ? (
        <Alert tone="error" title={t('app.session.error')}>
          {t('applications.error.description')}
        </Alert>
      ) : null}
      <Stack>
        <SignInButton
          label={t('app.sign-in-with-neoid')}
          onSignIn={() => {
            window.location.assign(`/v1/auth/login?return_to=${encodeURIComponent(returnTo)}`);
          }}
        />
      </Stack>
    </AuthLayout>
  );
}
