// @vitest-environment jsdom
import { clearMocks, mockIPC } from '@tauri-apps/api/mocks';
import { createApp, nextTick } from 'vue';
import { afterEach, expect, it, vi } from 'vitest';
import { defaultConfig } from './shared/domain';

afterEach(() => {
  clearMocks();
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
});

it.each(['Macintosh', 'Windows'])(
  'keeps the window drag region behind whiteboard controls on %s',
  // Each platform imports the full desktop shell with its own native detection.
  { timeout: 20_000 },
  async (platform) => {
    vi.resetModules();
    vi.stubGlobal('isTauri', true);
    vi.spyOn(navigator, 'userAgent', 'get').mockReturnValue(platform);
    vi.stubGlobal('localStorage', { getItem: () => null, setItem: vi.fn() });
    vi.stubGlobal('CSS', { escape: (s: string) => s });
    vi.stubGlobal(
      'ResizeObserver',
      class {
        observe() {}
        disconnect() {}
      },
    );
    vi.spyOn(HTMLCanvasElement.prototype, 'getContext').mockReturnValue(null);
    mockIPC(
      (cmd) => {
        if (cmd === 'load_config')
          return { ...defaultConfig(), reduceMotion: true, checkAppUpdates: false };
        if (cmd === 'entry_icons') return { icons: {} };
        if (cmd === 'list_plugins') return { plugins: [] };
        if (cmd === 'account_status') return { connected: false };
        if (cmd === 'update_status') return { phase: 'idle' };
        if (cmd === 'take_home_guide') return false;
        return null;
      },
      { shouldMockEvents: true },
    );

    const { default: App } = await import('./App.vue');
    const root = document.body.appendChild(document.createElement('div'));
    const app = createApp(App);
    const checkStrip = (parent: string) => {
      const strips = root.querySelectorAll('.titlebar-drag[data-tauri-drag-region]');
      expect(strips).toHaveLength(platform === 'Macintosh' ? 1 : 0);
      if (platform === 'Macintosh')
        expect(strips[0].parentElement).toBe(root.querySelector(parent));
    };
    try {
      app.mount(root);
      // jsdom does not implement the scroll reset used on page changes.
      root.querySelector<HTMLElement>('.desktop-content')!.scrollTo = vi.fn();
      const enter = '.home-hero-right button';
      await vi.waitFor(() => expect(root.querySelector(enter)).not.toBeNull());
      checkStrip('.desktop-main');

      root.querySelector<HTMLButtonElement>(enter)!.click();
      await nextTick();
      checkStrip('.spatial-stage');
      expect(root.querySelector('.desktop-main > .titlebar-drag')).toBeNull();

      // A subpage restores the shell strip even if the saved home is still spatial.
      root.querySelector<HTMLButtonElement>('.sp-art')!.click();
      await vi.waitFor(() => expect(root.querySelector('.profile-card')).not.toBeNull());
      checkStrip('.desktop-main');
      root.querySelector<HTMLButtonElement>('[data-nav-id="home"]')!.click();
      await vi.waitFor(() => expect(root.querySelector('.spatial-stage')).not.toBeNull());
      checkStrip('.spatial-stage');

      root.querySelector<HTMLButtonElement>('.sp-dots-trigger')!.click();
      await nextTick();
      root.querySelector<HTMLButtonElement>('[aria-label="主页风格"] button:last-child')!.click();
      await nextTick();
      expect(root.querySelector(enter)).not.toBeNull();
      checkStrip('.desktop-main');
    } finally {
      app.unmount();
      root.remove();
    }
  },
);
