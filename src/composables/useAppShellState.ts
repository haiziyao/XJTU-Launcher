import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue';
import { bridge, native } from '../shared/bridge';
import { applyCached } from '../shared/cache';
import { coursesForDay, defaultConfig, orderedPlugins } from '../shared/domain';
import { loadEntryIcons } from '../shared/icons';
import { normalizePet, petDisplayName, resolveAmbientPetState } from '../shared/pets';
import { initializeUpdates, updateStatus } from '../shared/updates';
import { ensureDirectSession } from '../features/campus/campusSession';
import { prefetchCampus } from '../features/campus/campusPrefetch';
import { resetLmsCaches } from '../features/campus/campusOverview';
import {
  DEFAULT_FONT_SETTINGS,
  FONT_PLUGIN_ID,
  applyFonts,
  normalizeFontSettings,
} from '../features/appearance/fonts';
import {
  WALLPAPER_MODES,
  applyAccent,
  normalizeAccent,
  resolveWallpaperSurface,
  sampleWallpaperImage,
  wallpaperMode,
  wallpaperPanelOpacity,
  wallpaperTokens,
  type WallpaperSample,
} from '../features/appearance/theme';
import type { CaptureTarget } from '../features/ppt-capture/capture/target';
import type {
  AccountStatus,
  AppConfig,
  CampusNoticeBoard,
  FontPluginSettings,
  NetworkCheck,
  PetState,
  PluginList,
  Timetable,
} from '../types';

export type ToastTone = NetworkCheck['tone'];
export type SettingsSection = 'appearance' | 'home' | 'updates' | 'storage';

const CORE_ROUTES = new Set([
  'home',
  'settings',
  'market',
  'personal',
  'accounts',
  'community',
  'agent',
  'workbench',
]);

const errorText = (e: unknown) => (e instanceof Error ? e.message : String(e));

export function useAppShellState() {
  const route = ref('home');
  const settingsSection = ref<SettingsSection>('appearance');
  /** Set when 思源学堂 hands a lesson to the capture page; that page reads it on mount. */
  const captureTarget = ref<CaptureTarget | null>(null);

  const config = ref(defaultConfig());
  const configLoaded = ref(false);
  const fontSettings = ref<FontPluginSettings>(DEFAULT_FONT_SETTINGS);
  const pluginList = ref<PluginList>({ plugins: [] });
  const account = ref<AccountStatus>({ connected: false, degree: null, apiKeySet: false });
  const timetable = ref<Timetable | null>(null);
  const notices = ref<CampusNoticeBoard | null>(null);
  const updateDialogOpen = ref(false);
  const noticesLoading = ref(false);
  const noticesError = ref('');
  const scheduleError = ref('');
  const scheduleLoading = ref(false);
  const ready = ref(false);
  const error = ref('');
  const saving = ref(false);
  const now = ref(new Date());
  const wallpaperSample = ref<WallpaperSample | null>(null);
  const petAction = ref<'checking' | 'ok' | 'vpn' | 'warn' | 'happy' | null>(null);
  const petActionMessage = ref('');
  const lastNetworkTone = ref<ToastTone | null>(null);
  const toast = ref<{ id: number; message: string; tone: ToastTone } | null>(null);

  let promptedUpdate = '';
  let petTimer: ReturnType<typeof setTimeout> | undefined;
  let toastTimer: ReturnType<typeof setTimeout> | undefined;
  let toastId = 0;
  let unlisten: (() => void) | undefined;
  const petUnlisteners: (() => void)[] = [];
  let timer: ReturnType<typeof setInterval> | undefined;
  let accountGeneration = 0;
  let wallpaperSampleGeneration = 0;
  let disposed = false;
  let pendingConfig: AppConfig | null = null;

  const petVariant = computed(() => normalizePet(config.value.pet));
  const fontPluginEnabled = computed(() => !config.value.disabledPlugins.includes(FONT_PLUGIN_ID));
  const sortedPlugins = computed(() => orderedPlugins(pluginList.value.plugins, config.value));
  const enabledPlugins = computed(() =>
    sortedPlugins.value.filter((p) => !config.value.disabledPlugins.includes(p.id)),
  );
  const activePlugin = computed(() => enabledPlugins.value.find((p) => p.id === route.value));
  // The campus workspace holds per-account data (including the local 资料库).
  // Remount it when the active account changes so a switch never leaves the
  // previous account's files or school rows on screen.
  const campusScope = computed(() =>
    [
      activePlugin.value?.id,
      account.value.studentId ?? account.value.name ?? '',
      account.value.degree ?? '',
    ].join(':'),
  );
  const showWallpaper = computed(() => !!config.value.wallpaper);
  // A wallpaper preset moves the veil, panels and controls together; its text
  // tokens are derived from the panel's worst-case backdrop, not plain white.
  const wallpaperPreset = computed(() => wallpaperMode(config.value.wallpaperDisplay));
  const wallpaperPanel = computed(() =>
    wallpaperPanelOpacity(config.value.wallpaperPanel, wallpaperPreset.value),
  );
  const wallpaperSurface = computed(() =>
    resolveWallpaperSurface(
      config.value.wallpaperTextTone,
      config.value.wallpaperTextBackdrop,
      wallpaperSample.value,
    ),
  );
  const wallpaperStyle = computed<Record<string, string>>(() =>
    showWallpaper.value
      ? wallpaperTokens(
          wallpaperPreset.value,
          wallpaperPanel.value,
          config.value.accent,
          wallpaperSurface.value,
        )
      : {},
  );
  const updateReady = computed(() =>
    ['available', 'downloading', 'installing', 'installed'].includes(
      updateStatus.value?.phase ?? '',
    ),
  );
  const timetableEnabled = computed(() =>
    sortedPlugins.value.some(
      (p) => p.page.type === 'timetable' && !config.value.disabledPlugins.includes(p.id),
    ),
  );
  const todayCourses = computed(() =>
    timetable.value ? coursesForDay(timetable.value, now.value) : [],
  );
  const currentHour = computed(() => now.value.getHours());
  const ambientPet = computed(() =>
    resolveAmbientPetState({
      hour: currentHour.value,
      updateReady: updateReady.value,
      todayCourses: todayCourses.value,
      lastNetworkTone: lastNetworkTone.value,
    }),
  );
  const petState = computed<PetState>(() => petAction.value ?? ambientPet.value.state);
  const petMessage = computed(() =>
    petAction.value ? petActionMessage.value : ambientPet.value.message,
  );
  const displayName = computed(
    () =>
      config.value.nickname ||
      account.value.name ||
      (account.value.connected ? '校园账号' : '未登录'),
  );
  const displayAvatar = computed(() => config.value.avatar || account.value.avatar);
  const identity = computed(() =>
    [displayName.value, account.value.studentId].filter(Boolean).join(' · '),
  );

  // Accent tokens live on the document root so teleported dialogs inherit them too.
  watch(() => config.value.accent, applyAccent, { immediate: true });
  // Sample the wallpaper's top-region brightness & contrast locally whenever it changes.
  watch(
    () => config.value.wallpaper,
    (src) => {
      const generation = ++wallpaperSampleGeneration;
      if (!src) {
        wallpaperSample.value = null;
        return;
      }
      void sampleWallpaperImage(src).then((sample) => {
        if (!disposed && generation === wallpaperSampleGeneration) {
          wallpaperSample.value = sample;
        }
      });
    },
    { immediate: true },
  );
  // The font plugin only changes the document when it is enabled; its settings
  // are still loaded while it is off so turning it on applies them at once.
  watch(
    [fontSettings, fontPluginEnabled],
    ([settings, enabled]) => void applyFonts(settings, enabled),
    { deep: true, immediate: true },
  );
  // Hiding the entry must not leave the app on a page with no way back.
  watch(
    () => config.value.agentSidebarVisible,
    (visible) => {
      if (!visible && route.value === 'agent') route.value = 'home';
    },
    { immediate: true },
  );
  // Open the release dialog once per version when the launch check finds one.
  watch(
    () => [updateStatus.value?.phase, updateStatus.value?.version] as const,
    ([phase, version]) => {
      if (phase === 'available' && version && promptedUpdate !== version) {
        promptedUpdate = version;
        updateDialogOpen.value = true;
      }
    },
    { immediate: true },
  );
  watch(enabledPlugins, () => {
    if (!CORE_ROUTES.has(route.value) && !activePlugin.value) route.value = 'home';
  });
  watch(route, () => {
    if (activePlugin.value?.page.type === 'timetable' && !timetable.value) void refreshTimetable();
  });

  function showToast(message: string, tone: ToastTone) {
    if (toastTimer) clearTimeout(toastTimer);
    toastId += 1;
    toast.value = { id: toastId, message, tone };
    // The network result is a glance-only message; it clears itself.
    toastTimer = setTimeout(() => (toast.value = null), 3000);
  }

  function openCapture(target: CaptureTarget) {
    const plugin = enabledPlugins.value.find((p) => p.page.type === 'pptCapture');
    if (!plugin) {
      showToast('回放截取已停用，先在「插件中心」里启用', 'neutral');
      return;
    }
    captureTarget.value = target;
    route.value = plugin.id;
  }

  function openSettings(section: SettingsSection = 'appearance') {
    settingsSection.value = section;
    route.value = 'settings';
    // The icon file is hand-edited; picking it up here means no restart.
    if (native) void loadEntryIcons();
  }

  async function reloadFontSettings() {
    try {
      fontSettings.value = normalizeFontSettings(
        await bridge.pluginSettings<FontPluginSettings>(FONT_PLUGIN_ID),
      );
    } catch {
      // A damaged plugin file falls back to the defaults in `applyFonts`.
    }
  }

  async function persist(next: AppConfig) {
    if (!configLoaded.value) return;
    const previous = config.value;
    config.value = next;
    pendingConfig = JSON.parse(JSON.stringify(next)) as AppConfig;
    if (saving.value) return;
    saving.value = true;
    let lastSaved = previous;
    try {
      while (pendingConfig) {
        const snapshot = pendingConfig;
        pendingConfig = null;
        try {
          await bridge.saveConfig(snapshot);
          lastSaved = snapshot;
        } catch (e) {
          error.value = errorText(e);
          if (!pendingConfig) config.value = lastSaved;
        }
      }
    } finally {
      saving.value = false;
    }
  }

  function cycleWallpaper() {
    const index = WALLPAPER_MODES.findIndex((mode) => mode.id === wallpaperPreset.value.id);
    const next = WALLPAPER_MODES[(index + 1) % WALLPAPER_MODES.length];
    void persist({ ...config.value, wallpaperDisplay: next.id });
  }

  async function reloadAccount() {
    const generation = ++accountGeneration;
    timetable.value = null;
    scheduleError.value = '';
    resetLmsCaches();
    try {
      const next = await bridge.account();
      if (!disposed && generation === accountGeneration) account.value = next;
    } catch (e) {
      error.value = errorText(e);
    }
  }

  /** A direct session was added; refresh flags without dropping the timetable. */
  async function refreshAccountStatus() {
    const generation = ++accountGeneration;
    try {
      const next = await bridge.account();
      if (!disposed && generation === accountGeneration) account.value = next;
    } catch (e) {
      error.value = errorText(e);
    }
  }

  /**
   * Prepare the extra direct CAS session (card, fitness) as soon as an account is
   * ready, rather than waiting for the first direct-only tool. Failures stay
   * silent: opening the tool retries and explains the reason.
   */
  async function warmDirectSession(status: AccountStatus) {
    if (status.accessMode !== 'webvpn' || status.directSession) return;
    const generation = accountGeneration;
    try {
      await ensureDirectSession();
    } catch {
      return;
    }
    if (disposed || generation !== accountGeneration) return;
    account.value = { ...account.value, directSession: true };
  }

  // Clicking the sidebar pet checks whether the campus host answers directly and,
  // if not, through WebVPN, then reports which network the app is on.
  async function checkNetwork() {
    if (petAction.value === 'checking') return;
    if (petTimer) clearTimeout(petTimer);
    if (toastTimer) clearTimeout(toastTimer);
    toast.value = null;
    petAction.value = 'checking';
    petActionMessage.value = '';
    const started = performance.now();
    let next: 'ok' | 'vpn' | 'warn' = 'warn';
    let tone: ToastTone = 'neutral';
    let message = '';
    let directSession = false;
    try {
      const result = await bridge.checkNetwork();
      message = result.message;
      tone = result.tone;
      directSession = result.directSession;
      lastNetworkTone.value = result.tone;
      next = result.tone === 'campus' ? 'ok' : result.tone === 'vpn' ? 'vpn' : 'warn';
    } catch (e) {
      lastNetworkTone.value = 'neutral';
      message = errorText(e);
    }
    // The self-check may have prepared the direct session in the background; pick
    // that up so card/fitness stop showing "需直连" without opening them first.
    if (account.value.accessMode === 'webvpn' && directSession && !account.value.directSession) {
      account.value = { ...account.value, directSession: true };
    }
    // A failed launch-time timetable fetch may have run before the self-check
    // renewed the campus session; try it again now that the check passed.
    if (scheduleError.value && (next === 'ok' || next === 'vpn')) void refreshTimetable();
    // Keep the thinking pose on screen long enough to read.
    await new Promise((resolve) =>
      setTimeout(resolve, Math.max(0, 900 - (performance.now() - started))),
    );
    if (disposed) return;
    petActionMessage.value = message;
    petAction.value = next;
    showToast(message, tone);
    petTimer = setTimeout(() => {
      petAction.value = null;
      petActionMessage.value = '';
    }, 3200);
  }

  function petCelebrate() {
    if (petAction.value === 'checking') return;
    if (petTimer) clearTimeout(petTimer);
    petAction.value = 'happy';
    petActionMessage.value = `${petDisplayName(petVariant.value)}被你摸开心啦`;
    petTimer = setTimeout(() => {
      petAction.value = null;
      petActionMessage.value = '';
    }, 2400);
  }

  async function refreshNotices() {
    if (!native || noticesLoading.value) return;
    noticesLoading.value = true;
    noticesError.value = '';
    try {
      const board = await bridge.notices('dean', 20);
      if (!disposed) notices.value = board;
    } catch (e) {
      if (!disposed) noticesError.value = errorText(e);
    } finally {
      if (!disposed) noticesLoading.value = false;
    }
  }

  async function openLink(url: string) {
    try {
      await bridge.openUrl(url);
    } catch (e) {
      error.value = errorText(e);
    }
  }

  /**
   * Hides only the sidebar entry of a settings-style plugin; the plugin keeps
   * running (字体美化 keeps applying fonts). The switch lives on that plugin's
   * own page, so 插件中心 still has a single on/off switch.
   */
  async function togglePluginSidebar(id: string) {
    const hidden = config.value.sidebarHiddenPlugins.includes(id);
    await persist({
      ...config.value,
      sidebarHiddenPlugins: hidden
        ? config.value.sidebarHiddenPlugins.filter((p) => p !== id)
        : [...config.value.sidebarHiddenPlugins, id],
    });
  }

  async function togglePlugin(id: string) {
    const disabled = config.value.disabledPlugins.includes(id);
    await persist({
      ...config.value,
      disabledPlugins: disabled
        ? config.value.disabledPlugins.filter((p) => p !== id)
        : [...config.value.disabledPlugins, id],
      // Turning a plugin off drops its hidden flag, so turning it back on
      // brings the entry back instead of silently staying invisible.
      sidebarHiddenPlugins: disabled
        ? config.value.sidebarHiddenPlugins
        : config.value.sidebarHiddenPlugins.filter((p) => p !== id),
    });
    if (!timetableEnabled.value) {
      timetable.value = null;
      scheduleError.value = '';
    }
  }

  /** 插件页内的「关闭插件」开关：关闭后回到主页，入口从侧栏消失。 */
  async function disablePlugin(id: string) {
    if (!config.value.disabledPlugins.includes(id)) await togglePlugin(id);
    if (route.value === id) route.value = 'home';
  }

  async function refreshTimetable() {
    if (scheduleLoading.value || !timetableEnabled.value || !account.value.connected) return;
    const generation = accountGeneration;
    scheduleLoading.value = true;
    scheduleError.value = '';
    try {
      const result = await bridge.timetable('cn.xjtu.timetable');
      if (!disposed && generation === accountGeneration && timetableEnabled.value) {
        timetable.value = result;
      }
    } catch (e) {
      if (!disposed && generation === accountGeneration) scheduleError.value = errorText(e);
    } finally {
      scheduleLoading.value = false;
    }
  }

  /** Show the stored timetable first, then refresh it in the background. */
  async function primeTimetable() {
    if (!timetableEnabled.value || !account.value.connected) return;
    const generation = accountGeneration;
    await applyCached<Timetable>('timetable', undefined, (value) => {
      if (
        !disposed &&
        generation === accountGeneration &&
        timetableEnabled.value &&
        !timetable.value
      )
        timetable.value = value;
    });
    if (!disposed && generation === accountGeneration) void refreshTimetable();
  }

  onMounted(async () => {
    if (!native) return;
    void loadEntryIcons();
    timer = setInterval(() => {
      now.value = new Date();
    }, 1000);
    const results = await Promise.allSettled([bridge.config(), bridge.plugins(), bridge.account()]);
    if (disposed) return;
    if (results[0].status === 'fulfilled') {
      config.value = {
        ...results[0].value,
        accent: normalizeAccent(results[0].value.accent),
        pet: normalizePet(results[0].value.pet),
      };
      configLoaded.value = true;
    } else error.value = errorText(results[0].reason);
    if (results[1].status === 'fulfilled') pluginList.value = results[1].value;
    else error.value = errorText(results[1].reason);
    if (results[2].status === 'fulfilled') {
      account.value = results[2].value;
      void warmDirectSession(results[2].value);
      void prefetchCampus(results[2].value);
    } else error.value = errorText(results[2].reason);
    try {
      const stop = await bridge.onAuth(async (event) => {
        if (disposed) return;
        if (event.state === 'success') {
          const generation = ++accountGeneration;
          timetable.value = null;
          scheduleError.value = '';
          resetLmsCaches();
          let next: AccountStatus | undefined;
          try {
            next = await bridge.account();
            if (!disposed && generation === accountGeneration) account.value = next;
          } catch (e) {
            error.value = errorText(e);
          }
          if (!disposed && generation === accountGeneration) void primeTimetable();
          if (next && !disposed && generation === accountGeneration) {
            void warmDirectSession(next);
            void prefetchCampus(next, true);
          }
        } else if (event.state === 'error') error.value = event.message;
      });
      if (disposed) stop();
      else unlisten = stop;
    } catch (e) {
      error.value = errorText(e);
    }
    try {
      const stops = await Promise.all([
        bridge.onPetOpenSettings(() => {
          if (disposed) return;
          const pet = enabledPlugins.value.find((plugin) => plugin.page.type === 'desktopPet');
          route.value = pet ? pet.id : 'market';
        }),
      ]);
      if (disposed) stops.forEach((stop) => stop());
      else petUnlisteners.push(...stops);
    } catch (e) {
      error.value = errorText(e);
    }
    ready.value = true;
    // Home can show today's courses right away from the stored timetable.
    void primeTimetable();
    // Public notice board on the home page; independent of the campus account.
    void refreshNotices();
    // Run the same self-check as the sidebar pet once per launch.
    setTimeout(() => void checkNetwork(), 1500);
    void initializeUpdates(config.value.checkAppUpdates).catch((e) => (error.value = errorText(e)));
    void reloadFontSettings();
  });

  onBeforeUnmount(() => {
    disposed = true;
    unlisten?.();
    petUnlisteners.forEach((stop) => stop());
    if (timer) clearInterval(timer);
    if (petTimer) clearTimeout(petTimer);
    if (toastTimer) clearTimeout(toastTimer);
  });

  return {
    route,
    settingsSection,
    captureTarget,
    config,
    configLoaded,
    fontSettings,
    account,
    timetable,
    notices,
    updateDialogOpen,
    noticesLoading,
    noticesError,
    scheduleError,
    scheduleLoading,
    ready,
    error,
    saving,
    now,
    petState,
    petMessage,
    petVariant,
    toast,
    sortedPlugins,
    activePlugin,
    campusScope,
    showWallpaper,
    wallpaperPreset,
    wallpaperSurface,
    wallpaperStyle,
    updateReady,
    timetableEnabled,
    todayCourses,
    displayName,
    displayAvatar,
    identity,
    openCapture,
    openSettings,
    persist,
    cycleWallpaper,
    reloadAccount,
    refreshAccountStatus,
    checkNetwork,
    refreshNotices,
    openLink,
    petCelebrate,
    togglePluginSidebar,
    togglePlugin,
    disablePlugin,
    refreshTimetable,
  };
}
