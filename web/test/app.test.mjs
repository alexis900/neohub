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
let ApplicationDetailPage;
let ApplicationFormPage;
let App;
let LoginScreen;
let WorkspaceHeader;
let WorkspaceSidebar;
let AccountView;
let ServiceFormPage;
let InstanceFormPage;
let ThemeProvider;
let applicationIdFromHash;
let routeFromHash;
let httpClient;
let mockClient;
let ApiError;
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
  await React.act(async () => {
    await new Promise((resolve) => setTimeout(resolve, 0));
  });
  return {
    dom,
    document: dom.window.document,
    async click(target) {
      await React.act(async () => {
        target.dispatchEvent(new dom.window.MouseEvent('click', { bubbles: true }));
      });
    },
    async flush() {
      await React.act(async () => {
        await new Promise((resolve) => setTimeout(resolve, 0));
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
  ({ ApplicationDetailView, ApplicationDetailPage } = await server.ssrLoadModule(
    './src/applications/Detail.tsx',
  ));
  ({ ApplicationFormPage } = await server.ssrLoadModule(
    './src/applications/ApplicationFormPage.tsx',
  ));
  ({ App } = await server.ssrLoadModule('./src/App.tsx'));
  ({ LoginScreen } = await server.ssrLoadModule('./src/auth/LoginScreen.tsx'));
  ({ WorkspaceHeader } = await server.ssrLoadModule('./src/layout/WorkspaceHeader.tsx'));
  ({ WorkspaceSidebar } = await server.ssrLoadModule('./src/layout/WorkspaceSidebar.tsx'));
  ({ AccountView } = await server.ssrLoadModule('./src/account/AccountView.tsx'));
  ({ ServiceFormPage } = await server.ssrLoadModule(
    './src/services/ServiceFormPage.tsx',
  ));
  ({ InstanceFormPage } = await server.ssrLoadModule(
    './src/services/InstanceFormPage.tsx',
  ));
  ({ ThemeProvider } = await server.ssrLoadModule('./src/theme/ThemeProvider.tsx'));
  ({ applicationIdFromHash, routeFromHash } = await server.ssrLoadModule('./src/app/routing.ts'));
  ({ httpClient } = await server.ssrLoadModule('./src/api/http.ts'));
  ({ mockClient } = await server.ssrLoadModule('./src/api/mock.ts'));
  ({ ApiError } = await server.ssrLoadModule('./src/api/types.ts'));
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

const services = [
  {
    id: 'svc-1',
    application_id: '01900000-0000-7000-8000-000000000001',
    application_slug: 'neoid',
    key: 'oidc',
    kind: 'oidc',
    name: 'NeoID OIDC',
    description: 'Proveedor OpenID Connect.',
    capabilities: ['health', 'openapi'],
    created_at: '2026-12-01T09:00:00Z',
    updated_at: '2026-12-15T10:30:00Z',
  },
  {
    id: 'svc-2',
    application_id: '01900000-0000-7000-8000-000000000001',
    application_slug: 'neoid',
    key: 'worker',
    kind: 'worker',
    name: 'Notificaciones',
    description: 'Trabajador de correo.',
    capabilities: ['health'],
    created_at: '2026-12-01T09:00:00Z',
    updated_at: '2026-12-15T10:30:00Z',
  },
];

const instances = [
  {
    id: 'svc-inst-1',
    service_id: 'svc-1',
    application_id: '01900000-0000-7000-8000-000000000001',
    installation_id: 'inst-1',
    environment_id: 'env-1',
    environment_key: 'homelab',
    environment_name: 'Homelab',
    base_url: 'https://oidc.neoid.home.arpa',
    status: 'active',
    version_detected: '0.5.0',
    last_seen_at: '2026-12-15T11:05:00Z',
    labels: ['identity', 'backend'],
    created_at: '2026-12-15T11:00:00Z',
    updated_at: '2026-12-15T11:05:00Z',
  },
];

const session = {
  subject: 'user-1',
  name: 'Ada Lovelace',
  email: 'ada@example.test',
  organization: { id: 'org-homelab', slug: 'homelab' },
  permissions: [
    'neohub.app.read',
    'neohub.app.manage',
    'neohub.service.read',
    'neohub.service.manage',
  ],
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

  it('offers application creation only with manage permission', () => {
    const manager = render(
      React.createElement(ApplicationsPage, {
        client: mockClient,
        neoidUrl: 'https://neoid.example',
        canManage: true,
      }),
    );
    assert.match(manager, /Nueva aplicación/);
    assert.match(manager, /href="#\/applications\/new"/);

    const reader = render(
      React.createElement(ApplicationsPage, {
        client: mockClient,
        neoidUrl: 'https://neoid.example',
      }),
    );
    assert.doesNotMatch(reader, /Nueva aplicación/);
    assert.doesNotMatch(reader, /applications\/new/);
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

describe('application CRUD', () => {
  it('shows edit and delete actions only with manage permission', () => {
    const manager = render(
      React.createElement(ApplicationDetailView, {
        detail,
        loading: false,
        error: false,
        neoidUrl: 'https://neoid.example',
        canManageApplications: true,
        onDelete: () => {},
      }),
    );
    assert.match(manager, /Editar/);
    assert.match(manager, /Eliminar/);
    assert.match(
      manager,
      /href="#\/applications\/01900000-0000-7000-8000-000000000001\/edit"/,
    );

    const reader = render(
      React.createElement(ApplicationDetailView, {
        detail,
        loading: false,
        error: false,
        neoidUrl: 'https://neoid.example',
      }),
    );
    assert.doesNotMatch(reader, /Editar/);
    assert.doesNotMatch(reader, /Eliminar/);
    assert.doesNotMatch(reader, /\/edit"/);
  });

  it('renders the create and edit form labels in both languages', () => {
    const create = render(
      React.createElement(ApplicationFormPage, {
        client: mockClient,
        onDone: () => {},
        onCancel: () => {},
      }),
    );
    assert.match(create, /Nueva aplicación/);
    assert.match(create, /Slug/);
    assert.match(create, /Aplicación en NeoID/);
    assert.match(create, /Crear aplicación/);
    assert.match(create, /Volver a aplicaciones/);
    assert.match(create, /href="#\/"/);

    const editLoading = render(
      React.createElement(ApplicationFormPage, {
        client: mockClient,
        applicationId: detail.id,
        onDone: () => {},
        onCancel: () => {},
      }),
    );
    assert.match(editLoading, /Editar aplicación/);
    assert.match(editLoading, /Cargando aplicación/);

    const english = render(
      React.createElement(ApplicationFormPage, {
        client: mockClient,
        onDone: () => {},
        onCancel: () => {},
      }),
      'en',
    );
    assert.match(english, /New application/);
    assert.match(english, /Create application/);
    assert.match(english, /Back to applications/);
  });

  it('creates an application with the form payload', async () => {
    let created = null;
    let doneId = null;
    const client = {
      createApplication: async (input) => {
        created = input;
        return { id: 'created-app', ...input };
      },
    };
    const view = await mount(
      React.createElement(ApplicationFormPage, {
        client,
        onDone: (id) => {
          doneId = id;
        },
        onCancel: () => {},
      }),
    );
    try {
      const setValue = (labelText, value) => {
        const label = Array.from(view.document.querySelectorAll('label')).find(
          (item) => item.textContent.startsWith(labelText),
        );
        assert.ok(label, `label ${labelText}`);
        const control = view.document.getElementById(label.getAttribute('for'));
        assert.ok(control, `control ${labelText}`);
        const prototype =
          control.tagName === 'TEXTAREA'
            ? view.dom.window.HTMLTextAreaElement.prototype
            : view.dom.window.HTMLInputElement.prototype;
        Object.getOwnPropertyDescriptor(prototype, 'value').set.call(control, value);
        control.dispatchEvent(new view.dom.window.Event('input', { bubbles: true }));
      };
      setValue('Slug', 'neodns');
      setValue('Nombre', 'NeoDNS');
      setValue('Resumen', 'DNS interno');
      setValue('Etiquetas', 'backend, identity');
      const form = view.document.querySelector('form');
      await React.act(async () => {
        form.dispatchEvent(
          new view.dom.window.Event('submit', { bubbles: true, cancelable: true }),
        );
      });
      await view.flush();
      assert.deepEqual(created, {
        slug: 'neodns',
        name: 'NeoDNS',
        summary: 'DNS interno',
        description_md: '',
        status: 'draft',
        homepage_url: '',
        docs_url: '',
        icon_url: '',
        neoid_application_slug: '',
        distribution_package: '',
        labels: ['backend', 'identity'],
      });
      assert.equal(doneId, 'created-app');
    } finally {
      await view.unmount();
    }
  });

  it('edits an application with the loaded revision and reports stale revisions', async () => {
    let updateCall = null;
    let doneId = null;
    const client = {
      getApplication: async () => ({ ...detail, revision: '"2"' }),
      updateApplication: async (id, revision, input) => {
        updateCall = { id, revision, input };
        return { ...detail, ...input };
      },
    };
    const view = await mount(
      React.createElement(ApplicationFormPage, {
        client,
        applicationId: detail.id,
        onDone: (id) => {
          doneId = id;
        },
        onCancel: () => {},
      }),
    );
    try {
      const nameLabel = Array.from(view.document.querySelectorAll('label')).find(
        (item) => item.textContent.startsWith('Nombre'),
      );
      const nameInput = view.document.getElementById(nameLabel.getAttribute('for'));
      assert.equal(nameInput.value, 'NeoID');
      const slugLabel = Array.from(view.document.querySelectorAll('label')).find(
        (item) => item.textContent.startsWith('Slug'),
      );
      const slugInput = view.document.getElementById(slugLabel.getAttribute('for'));
      assert.equal(slugInput.readOnly, true);
      assert.match(view.document.body.textContent, /El slug es inmutable/);
      Object.getOwnPropertyDescriptor(
        view.dom.window.HTMLInputElement.prototype,
        'value',
      ).set.call(nameInput, 'NeoID actualizado');
      nameInput.dispatchEvent(new view.dom.window.Event('input', { bubbles: true }));
      const form = view.document.querySelector('form');
      await React.act(async () => {
        form.dispatchEvent(
          new view.dom.window.Event('submit', { bubbles: true, cancelable: true }),
        );
      });
      await view.flush();
      assert.equal(updateCall.id, detail.id);
      assert.equal(updateCall.revision, '"2"');
      assert.equal(updateCall.input.name, 'NeoID actualizado');
      assert.equal(updateCall.input.slug, undefined);
      assert.equal(doneId, detail.id);
    } finally {
      await view.unmount();
    }

    const staleClient = {
      getApplication: async () => ({ ...detail, revision: '"2"' }),
      updateApplication: async () => {
        throw new ApiError(412, 'urn:neohub:precondition-failed');
      },
    };
    const stale = await mount(
      React.createElement(ApplicationFormPage, {
        client: staleClient,
        applicationId: detail.id,
        onDone: () => {},
        onCancel: () => {},
      }),
    );
    try {
      const form = stale.document.querySelector('form');
      await React.act(async () => {
        form.dispatchEvent(
          new stale.dom.window.Event('submit', { bubbles: true, cancelable: true }),
        );
      });
      await stale.flush();
      assert.match(
        stale.document.body.textContent,
        /La aplicación cambió mientras la editabas/,
      );
    } finally {
      await stale.unmount();
    }
  });

  it('confirms deletion with If-Match and explains step-up denial', async () => {
    const deleteCalls = [];
    const client = {
      getApplication: async () => ({ ...detail, revision: '"3"' }),
      listServices: async () => ({ items: [], next_cursor: null }),
      listInstances: async () => ({ items: [], next_cursor: null }),
      deleteApplication: async (id, revision) => {
        deleteCalls.push([id, revision]);
      },
    };
    const view = await mount(
      React.createElement(ApplicationDetailPage, {
        client,
        id: detail.id,
        neoidUrl: 'https://neoid.example',
        canReadServices: false,
        canManageApplications: true,
      }),
    );
    try {
      const dialogProto = view.dom.window.HTMLDialogElement?.prototype;
      if (dialogProto) {
        dialogProto.showModal = function showModal() {
          this.setAttribute('open', '');
        };
        dialogProto.close = function close() {
          this.removeAttribute('open');
        };
      }
      const deleteButton = Array.from(view.document.querySelectorAll('button')).find(
        (button) => button.textContent === 'Eliminar',
      );
      assert.ok(deleteButton);
      await view.click(deleteButton);
      assert.match(view.document.body.textContent, /Esta acción no se puede deshacer/);
      const confirmButton = Array.from(view.document.querySelectorAll('dialog button')).find(
        (button) => button.textContent === 'Eliminar',
      );
      assert.ok(confirmButton);
      await React.act(async () => {
        confirmButton.dispatchEvent(
          new view.dom.window.MouseEvent('click', { bubbles: true }),
        );
      });
      await view.flush();
      assert.deepEqual(deleteCalls, [[detail.id, '"3"']]);
    } finally {
      await view.unmount();
    }

    const deniedClient = {
      getApplication: async () => ({ ...detail, revision: '"3"' }),
      listServices: async () => ({ items: [], next_cursor: null }),
      listInstances: async () => ({ items: [], next_cursor: null }),
      deleteApplication: async () => {
        throw new ApiError(403, 'urn:neohub:step-up-required');
      },
    };
    const denied = await mount(
      React.createElement(ApplicationDetailPage, {
        client: deniedClient,
        id: detail.id,
        neoidUrl: 'https://neoid.example',
        canReadServices: false,
        canManageApplications: true,
      }),
    );
    try {
      const dialogProto = denied.dom.window.HTMLDialogElement?.prototype;
      if (dialogProto) {
        dialogProto.showModal = function showModal() {
          this.setAttribute('open', '');
        };
        dialogProto.close = function close() {
          this.removeAttribute('open');
        };
      }
      const deleteButton = Array.from(denied.document.querySelectorAll('button')).find(
        (button) => button.textContent === 'Eliminar',
      );
      await denied.click(deleteButton);
      const confirmButton = Array.from(denied.document.querySelectorAll('dialog button')).find(
        (button) => button.textContent === 'Eliminar',
      );
      await React.act(async () => {
        confirmButton.dispatchEvent(
          new denied.dom.window.MouseEvent('click', { bubbles: true }),
        );
      });
      await denied.flush();
      assert.match(denied.document.body.textContent, /segundo factor/);
    } finally {
      await denied.unmount();
    }
  });

  it('uses If-Match and CSRF for application writes and keeps the ETag on detail', async () => {
    const previousFetch = globalThis.fetch;
    const previousDocument = globalThis.document;
    const calls = [];
    globalThis.document = { cookie: '__Host-neohub_csrf=csrf-123' };
    globalThis.fetch = async (url, init) => {
      calls.push({ url, init });
      if (init?.method === 'DELETE') return new Response(null, { status: 204 });
      if (init?.method === 'POST' || init?.method === 'PUT') {
        return new Response(JSON.stringify({ id: 'app-1', slug: 'neodns', name: 'NeoDNS' }), {
          status: init.method === 'POST' ? 201 : 200,
          headers: { 'Content-Type': 'application/json', ETag: '"4"' },
        });
      }
      return new Response(
        JSON.stringify({
          id: 'app-1',
          slug: 'neodns',
          name: 'NeoDNS',
          releases: [],
          installations: [],
        }),
        { status: 200, headers: { 'Content-Type': 'application/json', ETag: '"4"' } },
      );
    };
    try {
      const fetched = await httpClient.getApplication('app-1');
      assert.equal(fetched.revision, '"4"');
      await httpClient.createApplication({ slug: 'neodns', name: 'NeoDNS' });
      await httpClient.updateApplication('app-1', '"4"', { name: 'NeoDNS 2' });
      await httpClient.deleteApplication('app-1', '"4"');
      assert.equal(calls[0].url, '/v1/applications/app-1');
      assert.equal(calls[1].url, '/v1/applications');
      assert.equal(calls[1].init.method, 'POST');
      assert.equal(calls[1].init.headers['X-CSRF-Token'], 'csrf-123');
      assert.equal(calls[2].init.method, 'PUT');
      assert.equal(calls[2].init.headers['If-Match'], '"4"');
      assert.equal(calls[2].init.headers['X-CSRF-Token'], 'csrf-123');
      assert.deepEqual(JSON.parse(calls[2].init.body), { name: 'NeoDNS 2' });
      assert.equal(calls[3].init.method, 'DELETE');
      assert.equal(calls[3].init.headers['If-Match'], '"4"');
      assert.equal(calls[3].init.headers['X-CSRF-Token'], 'csrf-123');
    } finally {
      globalThis.fetch = previousFetch;
      if (previousDocument === undefined) delete globalThis.document;
      else globalThis.document = previousDocument;
    }
  });
});

describe('application services', () => {
  it('renders services, capabilities, environments and detected versions', () => {
    const markup = render(
      React.createElement(ApplicationDetailView, {
        detail,
        loading: false,
        error: false,
        neoidUrl: 'https://neoid.example',
        services,
        instances,
        canManageServices: true,
      }),
    );
    assert.match(markup, /Servicios e instancias/);
    assert.match(markup, /NeoID OIDC/);
    assert.match(markup, /Notificaciones/);
    assert.match(markup, /OpenAPI/);
    assert.match(markup, /Salud/);
    assert.match(markup, /Homelab/);
    assert.match(markup, /0\.5\.0/);
    assert.match(markup, /https:\/\/oidc\.neoid\.home\.arpa/);
    assert.match(markup, /Añadir servicio/);
    assert.match(markup, /href="#\/applications\/01900000-0000-7000-8000-000000000001\/services\/new"/);
    assert.match(
      markup,
      /href="#\/applications\/01900000-0000-7000-8000-000000000001\/instances\/new\?service=svc-1"/,
    );
    assert.match(markup, /Sin instancias/);
    assert.match(
      markup,
      /href="#\/applications\/01900000-0000-7000-8000-000000000001\/instances\/new\?service=svc-2"/,
    );

    const english = render(
      React.createElement(ApplicationDetailView, {
        detail,
        loading: false,
        error: false,
        neoidUrl: 'https://neoid.example',
        services,
        instances,
      }),
      'en',
    );
    assert.match(english, /Services and instances/);
    assert.match(english, /Detected version/);
    assert.match(english, /No instances/);
    assert.doesNotMatch(english, /Añadir servicio/);
  });

  it('hides service URLs without read permission and explains missing services', () => {
    const forbidden = render(
      React.createElement(ApplicationDetailView, {
        detail,
        loading: false,
        error: false,
        neoidUrl: 'https://neoid.example',
        services,
        instances,
        canReadServices: false,
        canManageServices: true,
      }),
    );
    assert.match(forbidden, /neohub\.service\.read/);
    assert.doesNotMatch(forbidden, /https:\/\/oidc\.neoid\.home\.arpa/);
    assert.doesNotMatch(forbidden, /NeoID OIDC/);
    assert.doesNotMatch(forbidden, /Añadir servicio/);

    const empty = render(
      React.createElement(ApplicationDetailView, {
        detail,
        loading: false,
        error: false,
        neoidUrl: 'https://neoid.example',
        services: [],
        instances: [],
        canManageServices: true,
      }),
    );
    assert.match(empty, /Sin servicios/);
    assert.match(empty, /Añadir servicio/);
    assert.match(empty, /services\/new/);

    const error = render(
      React.createElement(ApplicationDetailView, {
        detail,
        loading: false,
        error: false,
        neoidUrl: 'https://neoid.example',
        services: null,
        instances: null,
        servicesError: true,
        onRetryServices: () => {},
      }),
    );
    assert.match(error, /No se pudieron cargar los servicios/);
    assert.match(error, /role="alert"/);
    assert.match(error, /Reintentar/);
  });

  it('renders the service and instance forms with translated labels', () => {
    const serviceForm = render(
      React.createElement(ServiceFormPage, {
        client: mockClient,
        applicationId: detail.id,
        onDone: () => {},
        onCancel: () => {},
      }),
    );
    assert.match(serviceForm, /Añadir servicio/);
    assert.match(serviceForm, /Clave/);
    assert.match(serviceForm, /Capacidades declaradas/);
    assert.match(serviceForm, /OpenAPI/);
    assert.match(serviceForm, /Crear servicio/);
    assert.match(serviceForm, /Volver a la aplicación/);

    const loading = render(
      React.createElement(InstanceFormPage, {
        client: mockClient,
        applicationId: detail.id,
        onDone: () => {},
        onCancel: () => {},
      }),
    );
    assert.match(loading, /Añadir instancia/);
    assert.match(loading, /Cargando datos del formulario/);
  });

  it('submits the service form and calls createService with the payload', async () => {
    let created = null;
    const client = {
      createService: async (input) => {
        created = input;
        return { id: 'new-service', ...input };
      },
    };
    let done = 0;
    const view = await mount(
      React.createElement(ServiceFormPage, {
        client,
        applicationId: detail.id,
        onDone: () => {
          done += 1;
        },
        onCancel: () => {},
      }),
    );
    try {
      const setValue = (labelText, value) => {
        const label = Array.from(view.document.querySelectorAll('label')).find(
          (item) => item.textContent.startsWith(labelText),
        );
        assert.ok(label, `label ${labelText}`);
        const control = view.document.getElementById(label.getAttribute('for'));
        assert.ok(control, `control ${labelText}`);
        const prototype =
          control.tagName === 'TEXTAREA'
            ? view.dom.window.HTMLTextAreaElement.prototype
            : view.dom.window.HTMLInputElement.prototype;
        Object.getOwnPropertyDescriptor(prototype, 'value').set.call(control, value);
        control.dispatchEvent(new view.dom.window.Event('input', { bubbles: true }));
      };
      setValue('Clave', 'api');
      setValue('Nombre', 'API');
      setValue('Descripción', 'API pública');
      const form = view.document.querySelector('form');
      await React.act(async () => {
        form.dispatchEvent(
          new view.dom.window.Event('submit', { bubbles: true, cancelable: true }),
        );
      });
      await view.flush();
      assert.deepEqual(created, {
        application_id: detail.id,
        key: 'api',
        kind: 'api',
        name: 'API',
        description: 'API pública',
        capabilities: ['health'],
      });
      assert.equal(done, 1);
    } finally {
      await view.unmount();
    }
  });

  it('loads the instance form and calls createInstance with selected options', async () => {
    let created = null;
    let done = 0;
    const client = {
      getApplication: async () => detail,
      listServices: async () => ({ items: services, next_cursor: null }),
      createInstance: async (input) => {
        created = input;
        return { id: 'new-instance', ...input };
      },
    };
    const view = await mount(
      React.createElement(InstanceFormPage, {
        client,
        applicationId: detail.id,
        initialServiceId: 'svc-1',
        canManageServices: true,
        onDone: () => {
          done += 1;
        },
        onCancel: () => {},
      }),
    );
    try {
      await view.flush();
      const selects = Array.from(view.document.querySelectorAll('select'));
      assert.equal(selects.length, 3);
      assert.equal(selects[0].value, 'svc-1');
      const setSelect = (element, value) => {
        Object.getOwnPropertyDescriptor(
          view.dom.window.HTMLSelectElement.prototype,
          'value',
        ).set.call(element, value);
        element.dispatchEvent(new view.dom.window.Event('change', { bubbles: true }));
      };
      setSelect(selects[1], detail.installations[0].id);
      const urlLabel = Array.from(view.document.querySelectorAll('label')).find(
        (item) => item.textContent.startsWith('URL de la instancia'),
      );
      const urlInput = view.document.getElementById(urlLabel.getAttribute('for'));
      Object.getOwnPropertyDescriptor(
        view.dom.window.HTMLInputElement.prototype,
        'value',
      ).set.call(urlInput, 'https://neoid.home.arpa');
      urlInput.dispatchEvent(new view.dom.window.Event('input', { bubbles: true }));
      const form = view.document.querySelector('form');
      await React.act(async () => {
        form.dispatchEvent(
          new view.dom.window.Event('submit', { bubbles: true, cancelable: true }),
        );
      });
      await view.flush();
      assert.deepEqual(created, {
        service_id: 'svc-1',
        installation_id: detail.installations[0].id,
        base_url: 'https://neoid.home.arpa',
        status: 'active',
        version_detected: undefined,
      });
      assert.equal(done, 1);
    } finally {
      await view.unmount();
    }
  });

  it('explains missing services or installations in the instance form', async () => {
    const noServices = render(
      React.createElement(InstanceFormPage, {
        client: {
          getApplication: async () => detail,
          listServices: async () => ({ items: [], next_cursor: null }),
          createInstance: async () => {
            throw new Error('unexpected');
          },
        },
        applicationId: detail.id,
        canManageServices: true,
        onDone: () => {},
        onCancel: () => {},
      }),
    );
    assert.match(noServices, /Cargando datos del formulario/);
    const view = await mount(
      React.createElement(InstanceFormPage, {
        client: {
          getApplication: async () => detail,
          listServices: async () => ({ items: [], next_cursor: null }),
          createInstance: async () => {
            throw new Error('unexpected');
          },
        },
        applicationId: detail.id,
        canManageServices: true,
        onDone: () => {},
        onCancel: () => {},
      }),
    );
    try {
      await view.flush();
      assert.match(view.document.body.textContent, /Sin servicios/);
      assert.ok(
        view.document.querySelector(
          'a[href="#/applications/01900000-0000-7000-8000-000000000001/services/new"]',
        ),
      );
    } finally {
      await view.unmount();
    }
    const viewNoInstallations = await mount(
      React.createElement(InstanceFormPage, {
        client: {
          getApplication: async () => ({ ...detail, installations: [] }),
          listServices: async () => ({ items: services, next_cursor: null }),
          createInstance: async () => {
            throw new Error('unexpected');
          },
        },
        applicationId: detail.id,
        onDone: () => {},
        onCancel: () => {},
      }),
    );
    try {
      await viewNoInstallations.flush();
      assert.match(viewNoInstallations.document.body.textContent, /Sin instalaciones/);
    } finally {
      await viewNoInstallations.unmount();
    }
  });

  it('posts service and instance creation as JSON with the CSRF token', async () => {
    const previousFetch = globalThis.fetch;
    const previousDocument = globalThis.document;
    const calls = [];
    globalThis.document = { cookie: '__Host-neohub_csrf=csrf-123' };
    globalThis.fetch = async (url, init) => {
      calls.push({ url, init });
      return new Response(JSON.stringify({ id: 'x' }), {
        status: 201,
        headers: { 'Content-Type': 'application/json' },
      });
    };
    try {
      await httpClient.createService({
        application_id: detail.id,
        key: 'api',
        kind: 'api',
        name: 'API',
        capabilities: ['health'],
      });
      await httpClient.createInstance({
        service_id: 'svc-1',
        installation_id: 'inst-1',
        base_url: 'https://neoid.home.arpa',
      });
      assert.equal(calls[0].url, '/v1/services');
      assert.equal(calls[0].init.method, 'POST');
      assert.equal(calls[0].init.headers['X-CSRF-Token'], 'csrf-123');
      assert.equal(calls[0].init.credentials, 'include');
      assert.deepEqual(JSON.parse(calls[0].init.body).key, 'api');
      assert.equal(calls[1].url, '/v1/instances');
      assert.equal(calls[1].init.method, 'POST');
      assert.equal(calls[1].init.headers['X-CSRF-Token'], 'csrf-123');
      assert.deepEqual(JSON.parse(calls[1].init.body).base_url, 'https://neoid.home.arpa');
    } finally {
      globalThis.fetch = previousFetch;
      if (previousDocument === undefined) delete globalThis.document;
      else globalThis.document = previousDocument;
    }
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
    assert.deepEqual(
      routeFromHash('#/applications/01900000-0000-7000-8000-000000000001/services/new'),
      { name: 'new-service', id: '01900000-0000-7000-8000-000000000001' },
    );
    assert.deepEqual(
      routeFromHash(
        '#/applications/01900000-0000-7000-8000-000000000001/instances/new?service=svc-1',
      ),
      {
        name: 'new-instance',
        id: '01900000-0000-7000-8000-000000000001',
        serviceId: 'svc-1',
      },
    );
    assert.deepEqual(
      routeFromHash('#/applications/01900000-0000-7000-8000-000000000001/instances/new'),
      {
        name: 'new-instance',
        id: '01900000-0000-7000-8000-000000000001',
        serviceId: null,
      },
    );
    assert.equal(
      applicationIdFromHash('#/applications/01900000-0000-7000-8000-000000000001/services/new'),
      null,
    );
    assert.deepEqual(routeFromHash('#/applications/new'), { name: 'new-application' });
    assert.deepEqual(routeFromHash('#/applications/new/'), { name: 'new-application' });
    assert.deepEqual(
      routeFromHash('#/applications/01900000-0000-7000-8000-000000000001/edit'),
      { name: 'edit-application', id: '01900000-0000-7000-8000-000000000001' },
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

    const servicesMarkup = render(
      React.createElement(ApplicationDetailView, {
        detail,
        loading: false,
        error: false,
        neoidUrl: 'https://neoid.example',
        services,
        instances,
        canManageServices: true,
      }),
    );
    const servicesViolations = await axeViolations(servicesMarkup);
    assert.equal(servicesViolations.length, 0, servicesViolations.join('\n'));

    const serviceFormMarkup = render(
      React.createElement(ServiceFormPage, {
        client: mockClient,
        applicationId: detail.id,
        onDone: () => {},
        onCancel: () => {},
      }),
    );
    const serviceFormViolations = await axeViolations(serviceFormMarkup);
    assert.equal(serviceFormViolations.length, 0, serviceFormViolations.join('\n'));

    const applicationFormMarkup = render(
      React.createElement(ApplicationFormPage, {
        client: mockClient,
        onDone: () => {},
        onCancel: () => {},
      }),
    );
    const applicationFormViolations = await axeViolations(applicationFormMarkup);
    assert.equal(applicationFormViolations.length, 0, applicationFormViolations.join('\n'));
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
