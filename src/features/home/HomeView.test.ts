// @vitest-environment jsdom
import { createApp, h, nextTick } from 'vue';
import { expect, it, vi } from 'vitest';
import { defaultConfig } from '../../shared/domain';
import HomeView from './HomeView.vue';
import { homeLayoutMode } from './useHomeLayout';

it('keeps a way back to classic if the whiteboard menu moves out of view', async ({
  onTestFinished,
}) => {
  let update: (entries: { intersectionRatio: number }[]) => void;
  const disconnect = vi.fn();
  vi.stubGlobal(
    'IntersectionObserver',
    class {
      constructor(callback: typeof update) {
        update = callback;
      }
      observe() {}
      disconnect = disconnect;
    },
  );
  vi.spyOn(HTMLCanvasElement.prototype, 'getContext').mockReturnValue(null);
  const config = { ...defaultConfig(), reduceMotion: true, homeSections: [] };
  const root = document.body.appendChild(document.createElement('div'));
  const app = createApp({
    render: () =>
      h(HomeView, {
        config,
        now: new Date(),
        plugins: [],
        account: { connected: false, degree: null, apiKeySet: false },
        connected: false,
        displayName: '',
        avatar: null,
        timetable: null,
        hasTimetable: false,
        timetableEnabled: true,
        courses: [],
        notices: null,
        noticesLoading: false,
        noticesError: '',
        loading: false,
        error: '',
        saving: false,
      }),
  });
  onTestFinished(() => {
    app.unmount();
    root.remove();
    vi.restoreAllMocks();
    vi.unstubAllGlobals();
  });
  app.mount(root);
  const exit = () => root.querySelector<HTMLButtonElement>('.sp-studio-fab');
  expect(homeLayoutMode.value).toBe('classic');
  root.querySelector<HTMLButtonElement>('.home-hero-right button')!.click();
  await nextTick();
  expect(homeLayoutMode.value).toBe('spatial');
  expect(exit()).toBeNull();
  update!([{ intersectionRatio: 0 }]);
  await nextTick();
  expect(exit()?.textContent).toContain('白板设置');
  update!([{ intersectionRatio: 1 }]);
  await nextTick();
  expect(exit()).toBeNull();
  update!([{ intersectionRatio: 0 }]);
  await nextTick();
  exit()!.click();
  await nextTick();
  const classic = root.querySelector<HTMLButtonElement>(
    '[aria-label="主页风格"] button:last-child',
  );
  expect(classic?.textContent).toBe('经典主页');
  classic!.click();
  await nextTick();
  expect(homeLayoutMode.value).toBe('classic');
  expect(disconnect).toHaveBeenCalled();
});
