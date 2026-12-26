// @vitest-environment jsdom
import { createApp, h, nextTick } from 'vue';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { bridge } from '../../shared/bridge';
import { defaultConfig } from '../../shared/domain';
import HomeView from './HomeView.vue';
import { homeLayoutMode, toggleSpatialWidget } from './useHomeLayout';

// useHomeLayout reads its initial preference at import time. Give each test
// file an empty profile, independent of the Node version's storage flags.
const useEmptyProfile = vi.hoisted(() => {
  const stub = () => {
    vi.stubGlobal('localStorage', { getItem: () => null, setItem: vi.fn() });
  };
  stub();
  return stub;
});
beforeEach(useEmptyProfile);

let unmount: (() => void) | undefined;
afterEach(async () => {
  unmount?.();
  unmount = undefined;
  homeLayoutMode.value = 'classic';
  await nextTick();
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
});

function mountHome() {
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
  unmount = () => {
    app.unmount();
    root.remove();
  };
  app.mount(root);
  return root;
}

const prompt = () => document.querySelector('dialog');
const click = (selector: string) => document.querySelector<HTMLButtonElement>(selector)!.click();

it('keeps a way back to classic if the whiteboard menu moves out of view', async () => {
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
  const root = mountHome();
  const exit = () => root.querySelector<HTMLButtonElement>('.sp-studio-fab');
  expect(homeLayoutMode.value).toBe('classic');
  click('.home-hero-right button');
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

it.each(['stay', 'escape', 'backdrop'])('keeps classic after dismissing with %s', async (how) => {
  const take = vi.spyOn(bridge, 'takeHomeGuide').mockResolvedValue(true);
  mountHome();
  await vi.waitFor(() => expect(prompt()?.textContent).toContain('试试灵动白板'));
  if (how === 'stay') click('.guide-actions .ghost');
  else if (how === 'escape')
    prompt()!.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape' }));
  else click('.home-guide');
  await nextTick();
  expect(prompt()).toBeNull();
  expect(homeLayoutMode.value).toBe('classic');
  expect(take.mock.calls).toEqual([['classic']]);
});

it('explains the return path only after opt-in, preserving the choice on acknowledgement', async () => {
  const take = vi
    .spyOn(bridge, 'takeHomeGuide')
    .mockResolvedValueOnce(true)
    .mockResolvedValueOnce(true)
    .mockResolvedValue(false);
  mountHome();
  await vi.waitFor(() => expect(prompt()?.textContent).toContain('试试白板'));
  click('.guide-actions .primary');
  await vi.waitFor(() => expect(prompt()?.textContent).toContain('想回经典主页？'));
  expect(prompt()?.textContent).toContain('点九宫格');
  expect(take.mock.calls).toEqual([['classic'], ['spatial']]);
  click('.guide-actions .primary');
  await nextTick();
  expect(prompt()).toBeNull();
  expect(homeLayoutMode.value).toBe('spatial');
  click('.sp-dots-trigger');
  await nextTick();
  click('[aria-label="主页风格"] button:last-child');
  await nextTick();
  expect(homeLayoutMode.value).toBe('classic');
  expect(prompt()).toBeNull();
});

it('points at the actual settings button if the actions widget was hidden', async () => {
  vi.spyOn(bridge, 'takeHomeGuide').mockResolvedValueOnce(true).mockResolvedValue(false);
  homeLayoutMode.value = 'spatial';
  toggleSpatialWidget('actions');
  try {
    mountHome();
    await vi.waitFor(() => expect(prompt()?.textContent).toContain('点「白板设置」'));
    expect(prompt()?.textContent).not.toContain('九宫格');
    click('.guide-focus');
    await nextTick();
    expect(prompt()).toBeNull();
    expect(document.querySelector('[aria-label="主页风格"]')).toBeTruthy();
  } finally {
    toggleSpatialWidget('actions');
  }
});

it('does not consume hints while hidden or show a delayed result on another page', async () => {
  let resolve: (show: boolean) => void;
  const take = vi.spyOn(bridge, 'takeHomeGuide').mockReturnValue(
    new Promise((r) => {
      resolve = r;
    }),
  );
  const hidden = vi.spyOn(document, 'hidden', 'get').mockReturnValue(true);
  mountHome();
  await nextTick();
  expect(take).not.toHaveBeenCalled();
  hidden.mockReturnValue(false);
  document.dispatchEvent(new Event('visibilitychange'));
  expect(take).toHaveBeenCalledWith('classic');
  unmount!();
  unmount = undefined;
  resolve!(true);
  await nextTick();
  expect(prompt()).toBeNull();
});

it('leaves the page usable when the hint cannot be recorded', async () => {
  const warn = vi.spyOn(console, 'warn').mockImplementation(() => {});
  vi.spyOn(bridge, 'takeHomeGuide').mockRejectedValueOnce('记录不可写');
  mountHome();
  await vi.waitFor(() => expect(warn).toHaveBeenCalledWith('主页引导不可用', '记录不可写'));
  expect(prompt()).toBeNull();
  click('.home-hero-right button');
  await nextTick();
  expect(homeLayoutMode.value).toBe('spatial');
});
