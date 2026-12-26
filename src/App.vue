<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref } from 'vue';
import { AlertCircle, ChevronLeft, Contrast, Wifi, WifiOff, X } from 'lucide-vue-next';
import { native } from './shared/bridge';
import { useAppShellState } from './composables/useAppShellState';
import { useSidebarNav } from './composables/useSidebarNav';
import { useSidebarResize } from './composables/useSidebarResize';
import { useSlidingIndicator } from './composables/useSlidingIndicator';
import { homeLayoutMode } from './features/home/useHomeLayout';
import AppRouter from './components/AppRouter.vue';
import SidebarPet from './components/SidebarPet.vue';
import UpdateDialog from './components/UpdateDialog.vue';
import EntryIcon from './components/ui/EntryIcon.vue';
import UiAvatar from './components/ui/UiAvatar.vue';
import UiIconButton from './components/ui/UiIconButton.vue';
import './styles/ui.css';
import './styles/pages.css';
import './styles/fonts.css';
import './styles/campus-v2.css';
import './styles/desktop-shell.css';
import './styles/pet-toast.css';
import './styles/pet-art.css';
import './styles/teamwork.css';

const WIDE_PLUGIN_TYPES = new Set([
  'campus',
  'pptCapture',
  'library',
  'teamWork',
  'lmsDrive',
  'admin',
]);

const shell = useAppShellState();
const {
  route,
  config,
  configLoaded,
  account,
  ready,
  error,
  petState,
  petMessage,
  petVariant,
  toast,
  sortedPlugins,
  activePlugin,
  showWallpaper,
  wallpaperPreset,
  wallpaperSurface,
  wallpaperStyle,
  updateReady,
  updateDialogOpen,
  displayName,
  displayAvatar,
  identity,
  persist,
  openSettings,
  cycleWallpaper,
  checkNetwork,
  petCelebrate,
} = shell;

const navigation = ref<HTMLElement | null>(null);
const content = ref<HTMLElement | null>(null);
const navIndicator = useSlidingIndicator(navigation, () => route.value);

const macNative = native && /Mac/.test(navigator.userAgent);
const windowsNative = native && /Windows/.test(navigator.userAgent);
// The embedded macOS title bar paints the window buttons over the rail's top-left.
const sidebarCollapsedWidth = macNative ? 76 : 64;

const isSpatialHome = computed(() => route.value === 'home' && homeLayoutMode.value === 'spatial');

const isWideRoute = computed(
  () =>
    route.value === 'workbench' ||
    (!!activePlugin.value && WIDE_PLUGIN_TYPES.has(activePlugin.value.page.type)),
);

const {
  width: sidebarWidth,
  collapsed: sidebarCollapsed,
  collapsedWidth,
  resizing,
  ...resize
} = useSidebarResize(config, configLoaded, persist, sidebarCollapsedWidth);

const { sidebarItems, footerItems, draggedEntry, startSidebarDrag, activateNav } = useSidebarNav({
  config,
  sortedPlugins,
  updateReady,
  navigation,
  route,
  persist,
  onOpenSettings: () => openSettings(),
  onOpenUpdate: () => {
    updateDialogOpen.value = true;
  },
});

/** The wheel over the pinned entries still scrolls the list above them. */
function scrollSidebarList(event: WheelEvent) {
  const list = navigation.value;
  if (!list) return;
  list.scrollTop += event.deltaY;
}

// Start each page at the top once the previous one has faded out.
function resetScroll() {
  content.value?.scrollTo({ top: 0 });
}

function toggleSidebar() {
  resize.cancel();
  void persist({ ...config.value, sidebarCollapsed: !config.value.sidebarCollapsed });
}

function onKey(event: KeyboardEvent) {
  if ((event.metaKey || event.ctrlKey) && event.key === '\\') {
    event.preventDefault();
    toggleSidebar();
  }
}

onMounted(() => {
  if (native) window.addEventListener('keydown', onKey);
});

onBeforeUnmount(() => {
  window.removeEventListener('keydown', onKey);
});
</script>

<template>
  <div v-if="!native" class="desktop-required">请从 XJTU Launcher 桌面应用打开。</div>
  <div
    v-else
    class="desktop-shell"
    :class="{
      'sidebar-collapsed': sidebarCollapsed,
      'sidebar-resizing': resizing,
      'mac-native': macNative,
      'platform-windows': windowsNative,
      'has-wallpaper': showWallpaper,
      'is-spatial-home': isSpatialHome,
      'wp-backdrop-plate': showWallpaper && wallpaperSurface.backdrop === 'plate',
      'tab-surfaces': config.pageTabSurfaces,
      'motion-ready': ready,
      'reduce-motion': config.reduceMotion,
    }"
    :style="{
      '--sidebar-width': sidebarWidth + 'px',
      '--sidebar-collapsed-width': collapsedWidth + 'px',
      ...wallpaperStyle,
    }"
  >
    <!-- Spans the whole window so sidebar width changes never rescale the image.
         An <img> src is patched only when it changes; a style binding would re-apply the
         multi-megabyte data URL on every clock tick and drag frame. -->
    <Transition name="fade">
      <div v-if="config.wallpaper" class="desktop-wallpaper" aria-hidden="true">
        <img :src="config.wallpaper" alt="" decoding="async" />
      </div>
    </Transition>
    <aside id="app-sidebar" class="desktop-sidebar" aria-label="侧栏">
      <div
        class="sidebar-top-space"
        :data-tauri-drag-region="macNative ? '' : undefined"
        aria-hidden="true"
      ></div>
      <SidebarPet
        :state="petState"
        :message="petMessage"
        :variant="petVariant"
        :collapsed="sidebarCollapsed"
        @check="checkNetwork"
        @pet="petCelebrate"
      />
      <nav class="desktop-navigation" aria-label="主导航">
        <div ref="navigation" class="nav-scroll">
          <span
            class="nav-indicator"
            :class="{ animated: navIndicator.animated.value }"
            :style="navIndicator.style.value"
            aria-hidden="true"
          ></span>
          <TransitionGroup
            tag="div"
            name="nav-swap"
            class="nav-section"
            :class="{ 'nav-dragging': !!draggedEntry }"
          >
            <template v-for="item in sidebarItems" :key="item.id">
              <button
                v-if="item.kind === 'entry'"
                class="desktop-nav-item"
                :class="{
                  selected: route === item.id,
                  dragging: draggedEntry === item.id,
                }"
                :data-indicator="item.id"
                :data-nav-id="item.id"
                :title="item.entry.title"
                :aria-label="item.entry.title"
                :aria-current="route === item.id ? 'page' : undefined"
                @pointerdown="startSidebarDrag($event, item.entry)"
                @click="activateNav(item.id)"
              >
                <EntryIcon :name="item.entry.iconName" :icon="item.entry.icon" :size="20" /><span>{{
                  item.entry.title
                }}</span>
              </button>
              <div v-else class="nav-divider" role="separator" aria-hidden="true"></div>
            </template>
          </TransitionGroup>
          <div class="nav-spacer"></div>
        </div>
        <!-- 应用设置 and 插件中心 sit outside the scroller: they stay put however
             long the plugin list above grows. They render as one row of icon
             buttons in both the expanded and collapsed rail. -->
        <div class="nav-section nav-pinned" @wheel="scrollSidebarList">
          <button
            v-for="item in footerItems"
            :key="item.id"
            class="nav-tool"
            :class="{ selected: route === item.id, 'update-entry': item.id === 'update' }"
            :title="item.title"
            :aria-label="item.title"
            :aria-current="route === item.id ? 'page' : undefined"
            @click="activateNav(item.id)"
          >
            <EntryIcon :name="item.iconName" :icon="item.icon" :size="16" />
            <i v-if="item.id === 'update'" class="update-dot" aria-hidden="true"></i>
          </button>
        </div>
      </nav>
      <div class="sidebar-footer" @wheel="scrollSidebarList">
        <button
          class="desktop-identity"
          :title="identity"
          :aria-label="identity + '，个人页面'"
          :aria-current="route === 'personal' || route === 'accounts' ? 'page' : undefined"
          :class="{ selected: route === 'personal' || route === 'accounts' }"
          @click="route = 'personal'"
        >
          <UiAvatar :src="displayAvatar" :size="sidebarCollapsed ? 28 : 24" />
          <span class="desktop-identity-text">
            <strong>{{ displayName }}</strong>
            <small>{{
              account.connected ? account.studentId || '校园账号已连接' : '个人资料'
            }}</small>
          </span>
        </button>
      </div>
    </aside>
    <div
      class="sidebar-resizer"
      role="separator"
      aria-label="调整侧栏宽度"
      aria-orientation="vertical"
      aria-controls="app-sidebar"
      :aria-valuemin="collapsedWidth"
      :aria-valuemax="320"
      :aria-valuenow="sidebarWidth"
      :aria-valuetext="sidebarCollapsed ? '已收起，向右拖动展开' : sidebarWidth + ' 像素'"
      :aria-disabled="!configLoaded"
      :tabindex="configLoaded ? 0 : -1"
      title="拖动调整宽度，拖到底自动收起，双击恢复默认"
      @pointerdown="resize.start"
      @pointermove="resize.move"
      @pointerup="resize.finish"
      @pointercancel="resize.cancel"
      @lostpointercapture="resize.cancel"
      @dblclick="resize.reset"
      @keydown="resize.key"
    ></div>
    <button
      class="sidebar-toggle"
      :aria-label="config.sidebarCollapsed ? '展开侧栏' : '收起侧栏'"
      :title="
        (config.sidebarCollapsed ? '展开侧栏' : '收起侧栏') +
        (macNative ? '（⌘\\）' : '（Ctrl+\\）')
      "
      :aria-expanded="!config.sidebarCollapsed"
      aria-controls="app-sidebar"
      :disabled="!configLoaded"
      @click="toggleSidebar"
    >
      <ChevronLeft :size="14" class="sidebar-toggle-icon" />
    </button>
    <main class="desktop-main">
      <Transition name="pet-toast">
        <div
          v-if="toast"
          :key="toast.id"
          class="pet-toast"
          :class="`is-${toast.tone}`"
          role="status"
        >
          <Wifi
            v-if="toast.tone === 'campus' || toast.tone === 'vpn'"
            :size="14"
            aria-hidden="true"
          />
          <WifiOff v-else :size="14" aria-hidden="true" />
          <span>{{ toast.message }}</span>
        </div>
      </Transition>
      <!-- The macOS title bar is embedded, so this strip keeps the window draggable. -->
      <div v-if="macNative" class="titlebar-drag" data-tauri-drag-region aria-hidden="true"></div>
      <!-- Cycles the wallpaper presets. Icon only: the label lives in the tooltip
           and in 设置 → 外观与交互, so this never competes with page actions. -->
      <button
        v-if="showWallpaper"
        type="button"
        class="wallpaper-switch"
        :title="`显示样式：${wallpaperPreset.label} · 点击切换`"
        :aria-label="`显示样式：${wallpaperPreset.label}，点击切换`"
        @click="cycleWallpaper"
      >
        <Contrast :size="15" aria-hidden="true" />
      </button>
      <div
        v-if="showWallpaper && wallpaperSurface.backdrop === 'feather'"
        class="wallpaper-feather"
        aria-hidden="true"
      ></div>
      <div ref="content" class="desktop-content">
        <div
          class="desktop-content-inner"
          :class="{ 'is-home': route === 'home', 'is-wide': isWideRoute }"
        >
          <Transition name="drop">
            <div v-if="error" class="notice desktop-error" role="alert">
              <AlertCircle :size="15" /><span>{{ error }}</span
              ><UiIconButton
                variant="inherit"
                size="xs"
                label="关闭提示"
                class="notice-close"
                @click="error = ''"
              >
                <X :size="14" />
              </UiIconButton>
            </div>
          </Transition>
          <Transition name="page" mode="out-in" @after-leave="resetScroll">
            <div :key="route" class="route-content">
              <AppRouter
                :ready="ready"
                :route="route"
                :settings-section="shell.settingsSection.value"
                :config="config"
                :config-loaded="configLoaded"
                :saving="shell.saving.value"
                :sorted-plugins="sortedPlugins"
                :active-plugin="activePlugin"
                :campus-scope="shell.campusScope.value"
                :account="account"
                :display-name="displayName"
                :display-avatar="displayAvatar"
                :now="shell.now.value"
                :timetable="shell.timetable.value"
                :timetable-enabled="shell.timetableEnabled.value"
                :today-courses="shell.todayCourses.value"
                :notices="shell.notices.value"
                :notices-loading="shell.noticesLoading.value"
                :notices-error="shell.noticesError.value"
                :schedule-loading="shell.scheduleLoading.value"
                :schedule-error="shell.scheduleError.value"
                :font-settings="shell.fontSettings.value"
                :capture-target="shell.captureTarget.value"
                @navigate="route = $event"
                @persist="persist"
                @open-link="shell.openLink"
                @refresh-timetable="shell.refreshTimetable"
                @refresh-notices="shell.refreshNotices"
                @toggle-plugin="shell.togglePlugin"
                @toggle-plugin-sidebar="shell.togglePluginSidebar"
                @disable-plugin="shell.disablePlugin"
                @reload-account="shell.reloadAccount"
                @refresh-account-status="shell.refreshAccountStatus"
                @update-timetable="shell.timetable.value = $event"
                @update-font-settings="shell.fontSettings.value = $event"
                @capture="shell.openCapture"
              />
            </div>
          </Transition>
        </div>
      </div>
    </main>
  </div>
  <UpdateDialog :open="updateDialogOpen" @close="updateDialogOpen = false" />
</template>
