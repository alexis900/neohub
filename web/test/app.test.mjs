import assert from 'node:assert/strict';
import { createRequire } from 'node:module';
import { after, before, describe, it } from 'node:test';
import React from 'react';
import { renderToStaticMarkup as renderRaw } from 'react-dom/server';
import { JSDOM } from 'jsdom';
import { createServer } from 'vite';

const require = createRequire(import.meta.url);
const axe = require('axe-core');

let server;
let I18nProvider;
let ApplicationsPage;
let ApplicationsTable;
let ApplicationDetailView;
let App;
let LoginScreen;
let WorkspaceHeader;
let WorkspaceSidebar;
let AccountView;
let ThemeProvider;
let applicationIdFromHash;
let routeFromHash;
let httpClient;
let mockClient;
let es;
let en;

function render(element, locale = 'es', theme = 'light') {
  return renderRaw(
    React.createElement(
      I18nProvider,
      { locale },
      React.createElement(ThemeProvider, { initialTheme: theme }, element),
    ),
  );
}

async function mount(element, locale = 'es', theme = 'light') {
  const dom = new JSDOM(
    '<!doctype html><html lang="es"><body><div id="root"></div></body></html>',
    { url: 'https://neohub.example/app/' },
  );
  const previous = {
    window: globalThis.window,
    document: globalThis.document,
    act: globalThis.IS_REACT_ACT_ENVIRONMENT,
  };
  globalThis.window = dom.window;
  globalThis.document = dom.window.document;
  globalThis.IS_REACT_ACT_ENVIRONMENT = true;
  const { createRoot } = await import('react-dom/client');
  const root = createRoot(dom.window.document.getElementById('root'));
  await React.act(async () => {
    root.render(
      React.createElement(
        I18nProvider,
        { locale },
        React.createElement(ThemeProvider, { initialTheme: theme }, element),
      ),
    );
  });
  return {
    dom,
    document: dom.window.document,
    async click(target) {
      await React.act(async () => {
        target.dispatchEvent(new dom.window.MouseEvent('click', { bubbles: true }));
      });
    },
    async unmount() {
      await React.act(async () => root.unmount());
      if (previous.window === undefined) delete globalThis.window;
      else globalThis.window = previous.window;
      if (previous.document === undefined) delete globalThis.document;
      else globalThis.document = previous.document;
      if (previous.act === undefined) delete globalThis.IS_REACT_ACT_ENVIRONMENT;
      else globalThis.IS_REACT_ACT_ENVIRONMENT = previous.act;
      dom.window.close();
    },
  };
}

async function axeViolations(markup) {
  const dom = new JSDOM(
    `<!doctype html><html lang="es"><head><title>NeoHub</title></head><body>${markup}</body></html>`,
    {
      url: 'https://neohub.example/app/',
      runScripts: 'outside-only',
      pretendToBeVisual: true,
    },
  );
  dom.window.eval(axe.source);
  const results = await dom.window.axe.run(dom.window.document, {
    runOnly: { type: 'tag', values: ['wcag2a', 'wcag2aa', 'wcag21a', 'wcag21aa'] },
    rules: { 'color-contrast': { enabled: false } },
  });
  const blocking = Array.from(results.violations).filter(
    ({ impact }) => impact === 'critical' || impact === 'serious',
  );
  const messages = blocking.map(({ id, help }) => `${id}: ${help}`);
  dom.window.close();
  return messages;
}

before(async () => {
  server = await createServer({
    configFile: new URL('../vite.config.ts', import.meta.url).pathname,
    root: new URL('..', import.meta.url).pathname,
    server: { middlewareMode: true },
    appType: 'custom',
  });
  ({ I18nProvider } = await server.ssrLoadModule('./src/i18n.tsx'));
  ({ ApplicationsPage, ApplicationsTable } = await server.ssrLoadModule(
    './src/applications/List.tsx',
  ));
  ({ ApplicationDetailView } = await server.ssrLoadModule('./src/applications/Detail.tsx'));
  ({ App } = await server.ssrLoadModule('./src/App.tsx'));
  ({ LoginScreen } = await server.ssrLoadModule('./src/auth/LoginScreen.tsx'));
  ({ WorkspaceHeader } = await server.ssrLoadModule('./src/layout/WorkspaceHeader.tsx'));
  ({ WorkspaceSidebar } = await server.ssrLoadModule('./src/layout/WorkspaceSidebar.tsx'));
  ({ AccountView } = await server.ssrLoadModule('./src/account/AccountView.tsx'));
  ({ ThemeProvider } = await server.ssrLoadModule('./src/theme/ThemeProvider.tsx'));
  ({ applicationIdFromHash, routeFromHash } = await server.ssrLoadModule('./src/app/routing.ts'));
  ({ httpClient } = await server.ssrLoadModule('./src/api/http.ts'));
  ({ mockClient } = await server.ssrLoadModule('./src/api/mock.ts'));
  ({ es } = await server.ssrLoadModule('./src/locales/es.ts'));
  ({ en } = await server.ssrLoadModule('./src/locales/en.ts'));
});

after(async () => {
  await server?.close();
});

const detail = {
  id: '01900000-0000-7000-8000-000000000001',
  slug: 'neoid',
  name: 'NeoID',
  summary: 'Proveedor de identidad',
  description_md: 'Identidad delegada.',
  homepage_url: 'https://neoid.home.arpa',
  docs_url: 'https://docs.home.arpa/neoid',
  icon_url: null,
  status: 'installed',
  installed: true,
  owner_organization_id: 'org-homelab',
  neoid_application_slug: 'neoid',
  distribution_package: 'neostore/neoid',
  labels: ['identity', 'backend'],
  created_at: '2026-12-01T09:00:00Z',
  updated_at: '2026-12-15T10:30:00Z',
  releases: [
    {
      id: 'rel-1',
      application_id: '01900000-0000-7000-8000-000000000001',
      version: '0.5.0',
      channel: 'stable',
      released_at: '2026-12-15T10:00:00Z',
      notes_url: 'https://docs.home.arpa/neoid/releases/0.5.0',
      source: 'ghcr.io/alexis900/neoid:0.5.0',
      created_at: '2026-12-15T10:05:00Z',
    },
  ],
  installations: [
    {
      id: 'inst-1',
      application_id: '01900000-0000-7000-8000-000000000001',
      environment_id: 'env-1',
      environment_key: 'homelab',
      environment_name: 'Homelab',
      organization_ref: 'org-homelab',
      base_url: 'https://neoid.home.arpa',
      status: 'active',
      installed_version: '0.5.0',
      installed_at: '2026-12-15T11:00:00Z',
      created_at: '2026-12-15T11:00:00Z',
      updated_at: '2026-12-15T11:00:00Z',
    },
  ],
};

const session = {
  subject: 'user-1',
  name: 'Ada Lovelace',
  email: 'ada@example.test',
  organization: { id: 'org-homelab', slug: 'homelab' },
  permissions: ['neohub.app.read', 'neohub.app.manage'],
  aal: 2,
  amr: ['pwd', 'otp'],
  auth_time: 0,
  csrf_token: null,
};

describe('i18n catalogs', () => {
  it('has the same keys in Spanish and English without empty values', () => {
    assert.deepEqual(Object.keys(es).sort(), Object.keys(en).sort());
    for (const catalog of [es, en]) {
      for (const [key, value] of Object.entries(catalog)) {
        assert.ok(value.trim().length > 0, `empty translation for ${key}`);
      }
    }
  });
});

describe('applications list', () => {
  it('renders the loading state on the page before data arrives', () => {
    const markup = render(
      React.createElement(ApplicationsPage, {
        client: mockClient,
        neoidUrl: 'https://neoid.example',
      }),
    );
    assert.match(markup, /Cargando aplicaciones/);
  });

  it('renders rows with links, text status and accessible external links', () => {
    const application = detail;
    const markup = render(
      React.createElement(ApplicationsTable, {
        items: [application],
        nextCursor: 'cursor-1',
        loading: false,
        loadingMore: false,
        error: false,
        neoidUrl: 'https://neoid.example/',
        onLoadMore: () => {},
      }),
    );
    assert.match(markup, /href="#\/applications\/01900000-0000-7000-8000-000000000001"/);
    assert.match(markup, /NeoID/);
    assert.match(markup, /<code>neoid<\/code>/);
    assert.match(markup, /Instalada/);
    assert.match(markup, /identity/);
    assert.match(markup, /href="https:\/\/neoid\.example\/app\/"/);
    assert.match(markup, /target="_blank"/);
    assert.match(markup, /rel="noopener noreferrer"/);
    assert.match(markup, /se abre en una pestaña nueva/);
    assert.match(markup, /Cargar más/);
  });

  it('renders empty and error states', () => {
    const empty = render(
      React.createElement(ApplicationsTable, {
        items: [],
        nextCursor: null,
        loading: false,
        loadingMore: false,
        error: false,
        neoidUrl: 'https://neoid.example',
      }),
    );
    assert.match(empty, /Sin aplicaciones/);
    assert.match(empty, /No hay aplicaciones que coincidan con los filtros/);

    const error = render(
      React.createElement(ApplicationsTable, {
        items: null,
        nextCursor: null,
        loading: false,
        loadingMore: false,
        error: true,
        neoidUrl: 'https://neoid.example',
      }),
    );
    assert.match(error, /No se pudieron cargar las aplicaciones/);
    assert.match(error, /role="alert"/);
  });

  it('renders filters in English when locale is en', () => {
    const markup = render(
      React.createElement(ApplicationsPage, {
        client: mockClient,
        neoidUrl: 'https://neoid.example',
      }),
      'en',
    );
    assert.match(markup, /Loading applications/);
    assert.match(markup, /All statuses/);
    assert.match(markup, /Label/);
  });
});

describe('application detail', () => {
  it('renders info, releases, environments, installations and NeoID links', () => {
    const markup = render(
      React.createElement(ApplicationDetailView, {
        detail,
        loading: false,
        error: false,
        neoidUrl: 'https://neoid.example',
      }),
    );
    assert.match(markup, /<h1[^>]*>NeoID<\/h1>/);
    assert.match(markup, /\/v1\/applications\/01900000-0000-7000-8000-000000000001/ === '' ? /never/ : /Volver a aplicaciones/);
    assert.match(markup, /0\.5\.0/);
    assert.match(markup, /stable/);
    assert.match(markup, /Notas de la versión/);
    assert.match(markup, /Homelab/);
    assert.match(markup, /homelab/);
    assert.match(markup, /https:\/\/neoid\.home\.arpa/);
    assert.match(markup, /Activa/);
    assert.match(markup, />neoid</);
    assert.match(markup, /Ver roles en NeoID/);
    assert.match(markup, /href="https:\/\/neoid\.example\/app\/"/);
    assert.match(markup, /href="https:\/\/neoid\.home\.arpa"/);
  });

  it('renders empty releases and installations', () => {
    const markup = render(
      React.createElement(ApplicationDetailView, {
        detail: { ...detail, releases: [], installations: [] },
        loading: false,
        error: false,
        neoidUrl: 'https://neoid.example',
      }),
    );
    assert.match(markup, /Sin versiones registradas/);
    assert.match(markup, /Sin instalaciones registradas/);
  });

  it('renders loading and error states', () => {
    const loading = render(
      React.createElement(ApplicationDetailView, {
        detail: null,
        loading: true,
        error: false,
        neoidUrl: 'https://neoid.example',
      }),
    );
    assert.match(loading, /Cargando aplicación/);

    const error = render(
      React.createElement(ApplicationDetailView, {
        detail: null,
        loading: false,
        error: true,
        neoidUrl: 'https://neoid.example',
      }),
    );
    assert.match(error, /No se pudo cargar la aplicación/);
    assert.match(error, /La aplicación no existe o no está disponible/);
  });
});

describe('app routing and shell', () => {
  it('parses application detail and account hashes', () => {
    assert.equal(
      applicationIdFromHash('#/applications/01900000-0000-7000-8000-000000000001'),
      '01900000-0000-7000-8000-000000000001',
    );
    assert.equal(applicationIdFromHash('#/'), null);
    assert.equal(applicationIdFromHash('#/applications/%E0%A4%A'), null);
    assert.deepEqual(routeFromHash('#/'), { name: 'applications' });
    assert.deepEqual(routeFromHash('#/account'), { name: 'account' });
    assert.deepEqual(routeFromHash('#/account/'), { name: 'account' });
    assert.deepEqual(
      routeFromHash('#/applications/01900000-0000-7000-8000-000000000001'),
      { name: 'application', id: '01900000-0000-7000-8000-000000000001' },
    );
  });

  it('renders the session loading state', () => {
    const markup = render(React.createElement(App, { client: mockClient }));
    assert.match(markup, /neo-auth-layout/);
    assert.match(markup, /Comprobando sesión/);
  });

  it('renders the delegated sign-in screen with shared layout and translated copy', () => {
    const markup = render(
      React.createElement(LoginScreen, { locale: 'es', onLocale: () => {} }),
    );
    assert.match(markup, /<main id="neo-main" class="neo-auth-layout"/);
    assert.match(markup, /neo-auth-layout__card/);
    assert.match(markup, /neo-auth-layout__corner/);
    assert.match(markup, /NeoHub/);
    assert.match(markup, /Inicia sesión con NeoID/);
    assert.match(markup, /NeoHub delega la autenticación y los permisos en NeoID/);
    assert.match(markup, /Iniciar sesión con NeoID/);
    assert.match(markup, /neo-sign-in-button/);
    assert.match(markup, /Necesitas un rol de NeoHub en la organización homelab/);
    assert.match(markup, /aria-label="Cambiar a modo oscuro"/);
    assert.match(markup, /aria-pressed="true"/);

    const english = render(
      React.createElement(LoginScreen, { locale: 'en', onLocale: () => {} }),
      'en',
    );
    assert.match(english, /Sign in with NeoID/);
    assert.match(english, /NeoHub delegates authentication and permissions to NeoID/);
    assert.match(english, /You need a NeoHub role/);
    assert.match(english, /aria-label="Switch to dark mode"/);

    const dark = render(
      React.createElement(LoginScreen, { locale: 'en', onLocale: () => {} }),
      'en',
      'dark',
    );
    assert.match(dark, /aria-label="Switch to light mode"/);
  });

  it('offers account, theme and locale controls in the workspace header', () => {
    const markup = render(
      React.createElement(WorkspaceHeader, {
        session,
        neoidUrl: 'https://neoid.example/',
        locale: 'es',
        onLocale: () => {},
        onAccount: () => {},
        onSignOut: () => {},
      }),
      'es',
      'dark',
    );
    assert.match(markup, /neo-header/);
    assert.match(markup, /aria-label="Cuenta de usuario"/);
    assert.match(markup, /neo-account-menu__trigger/);
    assert.match(markup, /Ada Lovelace/);
    assert.match(markup, /ada@example\.test/);
    assert.match(markup, /aria-label="Cambiar a modo claro"/);
    assert.match(markup, /aria-label="Español"/);
    assert.match(markup, /aria-label="English"/);
  });

  it('opens the account menu and runs account, NeoID and sign-out actions', async () => {
    let accountCalls = 0;
    let signOutCalls = 0;
    let opened = null;
    const view = await mount(
      React.createElement(WorkspaceHeader, {
        session,
        neoidUrl: 'https://neoid.example/',
        locale: 'es',
        onLocale: () => {},
        onAccount: () => {
          accountCalls += 1;
        },
        onSignOut: () => {
          signOutCalls += 1;
        },
      }),
    );
    try {
      view.dom.window.open = (...args) => {
        opened = args;
        return null;
      };
      const trigger = view.document.querySelector('button[aria-label="Cuenta de usuario"]');
      assert.ok(trigger);
      const items = () => Array.from(view.document.querySelectorAll('[role="menuitem"]'));
      await view.click(trigger);
      assert.deepEqual(
        items().map((item) => item.textContent),
        ['Configuración de la cuenta', 'Abrir NeoID', 'Cerrar sesión'],
      );
      assert.ok(items()[2].classList.contains('neo-menu__item--danger'));
      await view.click(items()[0]);
      assert.equal(accountCalls, 1);
      assert.equal(view.document.querySelector('[role="menu"]'), null);

      await view.click(trigger);
      await view.click(items()[1]);
      assert.equal(opened[0], 'https://neoid.example/app/');
      assert.equal(opened[1], '_blank');
      assert.equal(opened[2], 'noopener,noreferrer');
      assert.equal(view.document.querySelector('[role="menu"]'), null);

      await view.click(trigger);
      await view.click(items()[2]);
      assert.equal(signOutCalls, 1);
    } finally {
      await view.unmount();
    }
  });

  it('renders the account summary with profile details, permissions and sign-out', async () => {
    const markup = render(
      React.createElement(AccountView, {
        session,
        neoidUrl: 'https://neoid.example/',
        onSignOut: () => {},
      }),
    );
    assert.match(markup, /<h1[^>]*>Mi cuenta<\/h1>/);
    assert.match(markup, /Identidad, organización y permisos con los que accedes a NeoHub/);
    assert.match(markup, /neo-profile-summary__heading/);
    assert.match(markup, /Ada Lovelace/);
    assert.match(markup, /ada@example\.test/);
    assert.match(markup, /homelab/);
    assert.match(markup, /user-1/);
    assert.match(markup, /pwd, otp/);
    assert.match(markup, /neohub\.app\.read/);
    assert.match(markup, /neohub\.app\.manage/);
    assert.match(markup, /La contraseña, el MFA y el perfil se gestionan en NeoID/);
    assert.match(markup, /Abrir NeoID/);
    assert.match(markup, /Cerrar sesión/);

    const english = render(
      React.createElement(AccountView, {
        session,
        neoidUrl: 'https://neoid.example/',
        onSignOut: () => {},
      }),
      'en',
    );
    assert.match(english, /<h1[^>]*>My account<\/h1>/);
    assert.match(english, /Open NeoID/);
    assert.match(english, /Sign out/);

    const pending = render(
      React.createElement(AccountView, {
        session,
        neoidUrl: '',
        onSignOut: () => {},
        signingOut: true,
      }),
    );
    assert.match(pending, /Cerrando sesión/);

    let signOutCalls = 0;
    const view = await mount(
      React.createElement(AccountView, {
        session,
        neoidUrl: 'https://neoid.example/',
        onSignOut: () => {
          signOutCalls += 1;
        },
      }),
    );
    try {
      const button = Array.from(view.document.querySelectorAll('button')).find(
        (item) => item.textContent === 'Cerrar sesión',
      );
      assert.ok(button);
      await view.click(button);
      assert.equal(signOutCalls, 1);
    } finally {
      await view.unmount();
    }
  });

  it('links the account view from the sidebar', () => {
    const markup = render(
      React.createElement(WorkspaceSidebar, { selectedId: null, accountActive: true }),
    );
    assert.match(markup, /href="#\/account"/);
    assert.match(markup, /aria-current="page"/);
    assert.match(markup, /Mi cuenta/);
  });

  it('requests logout as JSON with the CSRF token', async () => {
    const previousFetch = globalThis.fetch;
    const previousDocument = globalThis.document;
    let captured = null;
    globalThis.document = { cookie: '__Host-neohub_csrf=csrf-123; theme=dark' };
    globalThis.fetch = async (url, init) => {
      captured = { url, init };
      return new Response(
        JSON.stringify({ logout_url: 'https://neoid.example/oauth2/logout?x=1' }),
        { status: 200, headers: { 'Content-Type': 'application/json' } },
      );
    };
    try {
      const url = await httpClient.logout();
      assert.equal(url, 'https://neoid.example/oauth2/logout?x=1');
      assert.equal(captured.url, '/v1/auth/logout');
      assert.equal(captured.init.method, 'POST');
      assert.equal(captured.init.credentials, 'include');
      assert.equal(captured.init.headers.Accept, 'application/json');
      assert.equal(captured.init.headers['X-CSRF-Token'], 'csrf-123');
    } finally {
      globalThis.fetch = previousFetch;
      if (previousDocument === undefined) delete globalThis.document;
      else globalThis.document = previousDocument;
    }
  });
});

describe('accessibility and keyboard', () => {
  it('has no critical or serious axe violations in list and detail views', async () => {
    const listMarkup = render(
      React.createElement(ApplicationsTable, {
        items: [detail],
        nextCursor: 'cursor-1',
        loading: false,
        loadingMore: false,
        error: false,
        neoidUrl: 'https://neoid.example',
      }),
    );
    const listViolations = await axeViolations(listMarkup);
    assert.equal(listViolations.length, 0, listViolations.join('\n'));

    const detailMarkup = render(
      React.createElement(ApplicationDetailView, {
        detail,
        loading: false,
        error: false,
        neoidUrl: 'https://neoid.example',
      }),
    );
    const detailViolations = await axeViolations(detailMarkup);
    assert.equal(detailViolations.length, 0, detailViolations.join('\n'));

    const accountMarkup = render(
      React.createElement(AccountView, {
        session,
        neoidUrl: 'https://neoid.example',
        onSignOut: () => {},
      }),
    );
    const accountViolations = await axeViolations(accountMarkup);
    assert.equal(accountViolations.length, 0, accountViolations.join('\n'));
  });

  it('uses native focusable controls and labelled filters', () => {
    const markup = render(
      React.createElement(ApplicationsPage, {
        client: mockClient,
        neoidUrl: 'https://neoid.example',
      }),
    );
    const dom = new JSDOM(
      `<!doctype html><html lang="es"><body>${markup}</body></html>`,
    );
    const document = dom.window.document;
    for (const control of document.querySelectorAll('input, select, textarea')) {
      const id = control.getAttribute('id');
      assert.ok(id, 'control needs an id');
      assert.ok(document.querySelector(`label[for="${id}"]`), 'control needs a label');
    }
    for (const element of document.querySelectorAll('[tabindex]')) {
      assert.ok(
        Number(element.getAttribute('tabindex')) <= 0,
        'no positive tabindex values',
      );
    }
    assert.equal(document.querySelectorAll('input[type="password"]').length, 0);
  });
});
