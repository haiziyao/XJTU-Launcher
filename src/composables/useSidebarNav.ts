import { computed, ref, type Component, type ComputedRef, type Ref } from 'vue';
import {
  Bot,
  Briefcase,
  Download,
  Home,
  LayoutGrid,
  MessagesSquare,
  Settings,
} from 'lucide-vue-next';
import { mergeSidebarOrder, orderSidebarEntries } from '../shared/domain';
import { pluginGlyph } from '../features/plugins/pluginGlyph';
import type { AppConfig, Plugin } from '../types';

export interface SidebarEntry {
  id: string;
  title: string;
  iconName: string;
  icon: Component;
  visible: boolean;
  primary: boolean;
}

export type SidebarItem =
  { kind: 'entry'; id: string; entry: SidebarEntry } | { kind: 'divider'; id: string };

// The divider is stored in the order as a marker, so it stays put while
// entries cross it instead of chasing the last main entry.
const SIDEBAR_DIVIDER = 'nav.divider';

export function useSidebarNav(options: {
  config: Ref<AppConfig>;
  sortedPlugins: ComputedRef<Plugin[]>;
  updateReady: ComputedRef<boolean>;
  navigation: Ref<HTMLElement | null>;
  route: Ref<string>;
  persist: (next: AppConfig) => Promise<void>;
  onOpenSettings: () => void;
  onOpenUpdate: () => void;
}) {
  const {
    config,
    sortedPlugins,
    updateReady,
    navigation,
    route,
    persist,
    onOpenSettings,
    onOpenUpdate,
  } = options;

  /** Hidden only when the user turned the entry off from the plugin's own page. */
  function pluginSidebarVisible(plugin: Plugin) {
    return (
      !config.value.disabledPlugins.includes(plugin.id) &&
      !config.value.sidebarHiddenPlugins.includes(plugin.id)
    );
  }

  const sidebarCandidates = computed<SidebarEntry[]>(() => {
    const entries: SidebarEntry[] = [
      { id: 'home', title: '主页', iconName: 'nav.home', icon: Home, visible: true, primary: true },
      {
        id: 'agent',
        title: 'Agent',
        iconName: 'nav.agent',
        icon: Bot,
        visible: config.value.agentSidebarVisible,
        primary: true,
      },
      {
        id: 'community',
        title: '社区广场',
        iconName: 'nav.community',
        icon: MessagesSquare,
        visible: true,
        primary: true,
      },
    ];
    for (const plugin of sortedPlugins.value) {
      if (plugin.page.type !== 'campus') continue;
      entries.push({
        id: plugin.id,
        title: plugin.name,
        iconName: `plugin.${plugin.id}`,
        icon: pluginGlyph(plugin),
        visible: pluginSidebarVisible(plugin),
        primary: true,
      });
    }
    entries.push({
      id: 'workbench',
      title: '工作台',
      iconName: 'nav.workbench',
      icon: Briefcase,
      visible: true,
      primary: true,
    });
    for (const plugin of sortedPlugins.value) {
      if (plugin.sidebar === false || plugin.page.type === 'campus') continue;
      entries.push({
        id: plugin.id,
        title: plugin.name,
        iconName: `plugin.${plugin.id}`,
        icon: pluginGlyph(plugin),
        visible: pluginSidebarVisible(plugin),
        primary: false,
      });
    }
    return orderSidebarEntries(
      entries,
      config.value.sidebarOrder.filter((id) => id !== SIDEBAR_DIVIDER),
    );
  });

  // The footer is deliberately fixed: it is not part of the draggable order.
  const footerEntries = computed<SidebarEntry[]>(() => [
    {
      id: 'market',
      title: '插件中心',
      iconName: 'nav.market',
      icon: LayoutGrid,
      visible: true,
      primary: false,
    },
    {
      id: 'settings',
      title: '应用设置',
      iconName: 'nav.settings',
      icon: Settings,
      visible: true,
      primary: false,
    },
    {
      id: 'update',
      title: '发现新版本',
      iconName: 'nav.update',
      icon: Download,
      visible: updateReady.value,
      primary: false,
    },
  ]);
  const footerItems = computed(() => footerEntries.value.filter((entry) => entry.visible));

  // Drag state. The whole list above the footer moves as one; hidden entries
  // keep their slots and the result is written back in one pass.
  const draggedEntry = ref('');
  const dragOrder = ref<string[] | null>(null);
  /** Entries above the divider while a drag is in progress. */
  const dragDividerAt = ref<number | null>(null);
  let dragPointer = 0;
  let dragStartY = 0;
  let dragId = '';
  let suppressNavClick = false;
  let dragGhost: HTMLElement | null = null;
  let dragGhostOffsetY = 0;

  const sidebarEntries = computed(() => {
    const base = sidebarCandidates.value.filter((entry) => entry.visible);
    if (!dragOrder.value) return base;
    const byId = new Map(base.map((entry) => [entry.id, entry]));
    return dragOrder.value
      .map((id) => byId.get(id))
      .filter((entry): entry is SidebarEntry => entry !== undefined);
  });

  /**
   * How many entries sit above the divider. A stored marker keeps the divider
   * anchored where it is; until the first drag it follows the last main entry.
   */
  const dividerSlot = computed(() => {
    if (dragDividerAt.value !== null) return dragDividerAt.value;
    const entries = sidebarEntries.value;
    if (!entries.some((entry) => !entry.primary)) return -1;
    const order = config.value.sidebarOrder;
    const marker = order.indexOf(SIDEBAR_DIVIDER);
    if (marker === -1) {
      const lastPrimary = [...entries].reverse().find((entry) => entry.primary);
      return lastPrimary ? entries.indexOf(lastPrimary) + 1 : 0;
    }
    const visible = new Set(entries.map((entry) => entry.id));
    return order.slice(0, marker).filter((id) => visible.has(id)).length;
  });

  const sidebarItems = computed<SidebarItem[]>(() => {
    const entries = sidebarEntries.value;
    const slot = dividerSlot.value;
    if (slot < 0) return entries.map((entry) => ({ kind: 'entry', id: entry.id, entry }));
    const items: SidebarItem[] = entries.map((entry) => ({
      kind: 'entry',
      id: entry.id,
      entry,
    }));
    items.splice(Math.max(0, Math.min(slot, entries.length)), 0, {
      kind: 'divider',
      id: SIDEBAR_DIVIDER,
    });
    return items;
  });

  /** A floating copy follows the pointer; the real row stays as a faded slot. */
  function liftSidebarItem(event: PointerEvent) {
    const origin = navigation.value?.querySelector<HTMLElement>(
      `[data-nav-id="${CSS.escape(dragId)}"]`,
    );
    if (!origin) return;
    const rect = origin.getBoundingClientRect();
    const ghost = origin.cloneNode(true) as HTMLElement;
    ghost.classList.add('nav-drag-ghost');
    ghost.classList.remove('selected', 'dragging');
    ghost.removeAttribute('data-indicator');
    ghost.removeAttribute('aria-current');
    ghost.style.width = `${rect.width}px`;
    ghost.style.height = `${rect.height}px`;
    ghost.style.left = `${rect.left}px`;
    ghost.style.top = `${rect.top}px`;
    dragGhostOffsetY = event.clientY - rect.top;
    document.body.appendChild(ghost);
    dragGhost = ghost;
  }

  function dropSidebarGhost() {
    dragGhost?.remove();
    dragGhost = null;
  }

  function saveSidebarOrder() {
    const visible = sidebarEntries.value.map((entry) => entry.id);
    const full = mergeSidebarOrder(
      sidebarCandidates.value.map((entry) => entry.id),
      visible,
    );
    const slot = dividerSlot.value;
    if (slot >= 0) {
      const anchor = slot > 0 ? visible[slot - 1] : '';
      const index = anchor ? full.indexOf(anchor) + 1 : 0;
      full.splice(index, 0, SIDEBAR_DIVIDER);
    }
    void persist({ ...config.value, sidebarOrder: full });
  }

  function startSidebarDrag(event: PointerEvent, entry: SidebarEntry) {
    if (event.button !== 0) return;
    dragPointer = event.pointerId;
    dragStartY = event.clientY;
    dragId = entry.id;
    draggedEntry.value = '';
    window.addEventListener('pointermove', moveSidebarDrag);
    window.addEventListener('pointerup', endSidebarDrag);
    window.addEventListener('pointercancel', endSidebarDrag);
  }

  function moveSidebarDrag(event: PointerEvent) {
    if (event.pointerId !== dragPointer) return;
    if (!draggedEntry.value) {
      if (Math.abs(event.clientY - dragStartY) < 4) return;
      dragDividerAt.value = dividerSlot.value;
      dragOrder.value = sidebarEntries.value.map((entry) => entry.id);
      draggedEntry.value = dragId;
      liftSidebarItem(event);
      event.preventDefault();
    }
    if (dragGhost) dragGhost.style.top = `${event.clientY - dragGhostOffsetY}px`;
    const order = dragOrder.value;
    const buttons = navigation.value?.querySelectorAll<HTMLElement>('[data-nav-id]');
    if (!order || !buttons?.length) return;
    let target = 0;
    buttons.forEach((button, index) => {
      const rect = button.getBoundingClientRect();
      if (event.clientY > rect.top + rect.height / 2) target = index + 1;
    });
    const from = order.indexOf(dragId);
    if (from === -1) return;
    if (from < target) target -= 1;
    target = Math.max(0, Math.min(target, order.length - 1));
    const slot = dragDividerAt.value;
    if (slot !== null && slot >= 0) {
      // Which side of the line the pointer is on decides the drop side, so the
      // area right under the divider is usable instead of a dead zone.
      const base = from < slot ? slot - 1 : slot;
      const divider = navigation.value?.querySelector<HTMLElement>('.nav-divider');
      const above = divider
        ? event.clientY < divider.getBoundingClientRect().top + divider.offsetHeight / 2
        : from < slot;
      target = above ? Math.min(target, base) : Math.max(target, base);
      target = Math.max(0, Math.min(target, order.length - 1));
      dragDividerAt.value = above ? base + 1 : base;
    }
    if (target === from) return;
    const next = [...order];
    next.splice(target, 0, ...next.splice(from, 1));
    dragOrder.value = next;
  }

  function endSidebarDrag(event: PointerEvent) {
    if (event.pointerId !== dragPointer) return;
    window.removeEventListener('pointermove', moveSidebarDrag);
    window.removeEventListener('pointerup', endSidebarDrag);
    window.removeEventListener('pointercancel', endSidebarDrag);
    const order = dragOrder.value;
    if (order) {
      saveSidebarOrder();
      // A drag ends with a click on the item it started from; ignore that one.
      suppressNavClick = true;
      setTimeout(() => (suppressNavClick = false), 0);
    }
    dropSidebarGhost();
    draggedEntry.value = '';
    dragOrder.value = null;
    dragDividerAt.value = null;
  }

  function activateNav(id: string) {
    if (suppressNavClick) {
      suppressNavClick = false;
      return;
    }
    if (id === 'update') {
      onOpenUpdate();
      return;
    }
    if (id === 'settings') {
      onOpenSettings();
      return;
    }
    route.value = id;
  }

  return {
    sidebarItems,
    footerItems,
    draggedEntry,
    startSidebarDrag,
    activateNav,
  };
}
