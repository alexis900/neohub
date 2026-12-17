import { Sidebar, SidebarGroup, SidebarItem } from '@neoui/react';
import { useI18n } from '../i18n.js';

export function WorkspaceSidebar({ selectedId }: { selectedId: string | null }) {
  const { t } = useI18n();
  return (
    <Sidebar label={t('app.navigation')}>
      <SidebarGroup label={t('app.name')}>
        <SidebarItem href="#/" active={selectedId === null}>
          {t('applications.title')}
        </SidebarItem>
      </SidebarGroup>
    </Sidebar>
  );
}
