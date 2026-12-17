import { Sidebar, SidebarGroup, SidebarItem } from '@neoui/react';
import { useI18n } from '../i18n.js';

export function WorkspaceSidebar({
  selectedId,
  accountActive,
}: {
  selectedId: string | null;
  accountActive: boolean;
}) {
  const { t } = useI18n();
  return (
    <Sidebar label={t('app.navigation')}>
      <SidebarGroup label={t('app.name')}>
        <SidebarItem href="#/" active={selectedId === null && !accountActive}>
          {t('applications.title')}
        </SidebarItem>
      </SidebarGroup>
      <SidebarGroup label={t('account.group')}>
        <SidebarItem href="#/account" active={accountActive}>
          {t('account.title')}
        </SidebarItem>
      </SidebarGroup>
    </Sidebar>
  );
}
