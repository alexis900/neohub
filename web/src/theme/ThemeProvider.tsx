import { useCallback, useState, type ReactNode } from 'react';
import {
  ThemeProvider as NeoThemeProvider,
  type NeoThemePreference,
} from '@neoui/react';

export const THEME_STORAGE_KEY = 'neohub.theme';

function storedTheme(): NeoThemePreference {
  if (typeof window === 'undefined') return 'system';
  try {
    const stored = window.localStorage.getItem(THEME_STORAGE_KEY);
    if (stored === 'light' || stored === 'dark' || stored === 'system') return stored;
  } catch {
    // Storage can be unavailable in restricted browser contexts.
  }
  return 'system';
}

function persistTheme(theme: NeoThemePreference) {
  if (typeof window === 'undefined') return;
  try {
    window.localStorage.setItem(THEME_STORAGE_KEY, theme);
  } catch {
    // Ignore storage failures; the selected theme still applies to the session.
  }
}

export function ThemeProvider({
  children,
  initialTheme,
}: {
  children: ReactNode;
  initialTheme?: NeoThemePreference;
}) {
  const [theme, setThemeState] = useState<NeoThemePreference>(
    () => initialTheme ?? storedTheme(),
  );
  const changeTheme = useCallback((next: NeoThemePreference) => {
    setThemeState(next);
    persistTheme(next);
  }, []);

  return (
    <NeoThemeProvider theme={theme} onThemeChange={changeTheme}>
      {children}
    </NeoThemeProvider>
  );
}

export type { NeoThemePreference } from '@neoui/react';
