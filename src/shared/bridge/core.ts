import { invoke, isTauri } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { open } from '@tauri-apps/plugin-dialog';
import type {
  AppConfig,
  EntryIconSet,
  FontDownloadProgress,
  FontLibraryState,
  ImageCrop,
  InstalledFont,
  PersonalImageKind,
  PetDesktopView,
  PluginList,
  StoragePreview,
  StorageReport,
  StorageStatus,
  UpdateStatus,
} from '../../types';

export const native = isTauri();
const checkedHomeGuides = new Set<'classic' | 'spatial'>();

export function requireNative(): void {
  if (!native) throw new Error('请从 XJTU Launcher 桌面应用打开。');
}

export const coreBridge = {
  async takeHomeGuide(mode: 'classic' | 'spatial') {
    if (!native || checkedHomeGuides.has(mode)) return false;
    const show = await invoke<boolean>('take_home_guide', { mode });
    checkedHomeGuides.add(mode);
    return show;
  },
  // Entry icons under `~/.xjtu-launcher/resources/icons`; never an error, an
  // empty set just means every entry keeps its built-in glyph.
  entryIcons: () => invoke<EntryIconSet>('entry_icons'),
  /** Save a capture export (base64) to the user-chosen absolute path. */
  saveExport: (path: string, data: string) => invoke<number>('save_export', { path, data }),
  // Save dialogs start inside the data folder's downloads directory. The
  // backend builds the path so the page never invents one; if the folder
  // cannot be created the dialog falls back to the bare file name.
  async saveTarget(name: string): Promise<string> {
    requireNative();
    try {
      return await invoke<string>('storage_download_path', { name });
    } catch {
      return name;
    }
  },
  // Paths the interface shows use `~/...` so an account name never appears.
  async displayPath(path: string): Promise<string> {
    requireNative();
    try {
      return await invoke<string>('storage_display_path', { path });
    } catch {
      return path;
    }
  },
  storageStatus: () => invoke<StorageStatus>('storage_status'),
  storagePreview: (target: string) => invoke<StoragePreview>('storage_preview', { target }),
  storageMigrate: (target: string) => invoke<StorageReport>('storage_migrate', { target }),
  storageReveal: () => invoke<void>('storage_reveal'),
  updateStatus: () => invoke<UpdateStatus>('update_status'),
  checkUpdate: () => invoke<UpdateStatus>('check_app_update'),
  installUpdate: () => invoke<void>('install_app_update'),
  restartUpdatedApp: () => invoke<void>('restart_after_update'),
  /** Picks a source image; the preview is a blob URL the caller must revoke. */
  async pickPersonalImage(
    kind: PersonalImageKind,
  ): Promise<{ path: string; preview: string } | null> {
    requireNative();
    const path = await open({
      multiple: false,
      directory: false,
      title: kind === 'avatar' ? '选择头像' : '选择壁纸',
      filters: [{ name: '图片', extensions: ['png', 'jpg', 'jpeg', 'webp'] }],
    });
    if (!path) return null;
    // Raw bytes let the webview decode the preview natively instead of waiting on Rust.
    const bytes = await invoke<ArrayBuffer>('personal_image_source', { path, kind });
    const ext = path.split('.').pop()?.toLowerCase();
    const type = ext === 'png' ? 'image/png' : ext === 'webp' ? 'image/webp' : 'image/jpeg';
    return { path, preview: URL.createObjectURL(new Blob([bytes], { type })) };
  },
  cropPersonalImage(path: string, kind: PersonalImageKind, crop: ImageCrop): Promise<string> {
    requireNative();
    return invoke('read_personal_image', { path, kind, crop });
  },
  async config(): Promise<AppConfig> {
    requireNative();
    return invoke('load_config');
  },
  async saveConfig(config: AppConfig): Promise<void> {
    requireNative();
    return invoke('save_config', { config });
  },
  async plugins(): Promise<PluginList> {
    requireNative();
    return invoke('list_plugins');
  },
  async pluginSettings<T>(id: string): Promise<T> {
    requireNative();
    return invoke<T>('plugin_settings', { id });
  },
  async savePluginSettings<T>(id: string, settings: T): Promise<T> {
    requireNative();
    return invoke<T>('save_plugin_settings', { id, settings });
  },
  async fontsState(): Promise<FontLibraryState> {
    requireNative();
    return invoke('fonts_state');
  },
  async fontDownload(id: string): Promise<InstalledFont> {
    requireNative();
    return invoke('font_download', { id });
  },
  async fontDownloadCancel(id: string): Promise<boolean> {
    requireNative();
    return invoke('font_download_cancel', { id });
  },
  async fontAddLocal(): Promise<InstalledFont | null> {
    requireNative();
    const path = await open({
      multiple: false,
      directory: false,
      title: '添加字体',
      filters: [{ name: '字体', extensions: ['ttf', 'otf', 'woff', 'woff2'] }],
    });
    if (!path) return null;
    return invoke('font_add_local', { path });
  },
  async fontRemove(id: string): Promise<void> {
    requireNative();
    return invoke('font_remove', { id });
  },
  /** Raw font bytes for `FontFace`; no file path ever reaches the page. */
  async fontData(id: string): Promise<ArrayBuffer> {
    requireNative();
    return invoke('font_data', { id });
  },
  async onFontDownload(callback: (progress: FontDownloadProgress) => void): Promise<() => void> {
    requireNative();
    return listen<FontDownloadProgress>('font-download', (event) => callback(event.payload));
  },
  async openUrl(url: string): Promise<void> {
    requireNative();
    return invoke('open_external', { url });
  },
  async petView(): Promise<PetDesktopView> {
    requireNative();
    return invoke('pet_view');
  },
  async petRestore(): Promise<void> {
    requireNative();
    return invoke('pet_restore');
  },
  async petOpenSettings(): Promise<void> {
    requireNative();
    return invoke('pet_open_settings');
  },
  async petSetBarHidden(hidden: boolean): Promise<PetDesktopView> {
    requireNative();
    return invoke('pet_set_bar_hidden', { hidden });
  },
  async petPreview(): Promise<void> {
    requireNative();
    return invoke('pet_preview');
  },
  async petPushNotification(source: string, text: string, key?: string): Promise<void> {
    requireNative();
    return invoke('pet_push_notification', { source, text, key: key ?? null });
  },
  async onPetNotifications(callback: () => void): Promise<() => void> {
    requireNative();
    return listen('pet-notifications', () => callback());
  },
  async onPetSettings(callback: () => void): Promise<() => void> {
    requireNative();
    return listen('pet-settings', () => callback());
  },
  async onPetOpenSettings(callback: () => void): Promise<() => void> {
    requireNative();
    return listen('pet-open-settings', () => callback());
  },
};
