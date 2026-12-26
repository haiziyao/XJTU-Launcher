import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { nextTick } from 'vue';

const key = 'xjtu-launcher:home-spatial:v2';
const legacy = 'xjtu-launcher:home-spatial:v1';

async function reload() {
  vi.resetModules();
  return import('./useHomeLayout');
}

beforeEach(() => {
  const values = new Map<string, string>();
  vi.stubGlobal('localStorage', {
    getItem: (name: string) => values.get(name) ?? null,
    setItem: (name: string, value: string) => values.set(name, value),
  });
});

afterEach(() => {
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
  vi.useRealTimers();
});

it('remembers both homepage choices without resetting the board', async () => {
  vi.useFakeTimers();
  const board = await reload();
  expect(board.homeLayoutMode.value).toBe('spatial');
  board.spatialPalette.value = 'mint';
  board.calendarMarkStyle.value = 'count';
  board.moveSpatialWidget('clock', { x: 210, y: 125 });
  board.toggleSpatialWidget('actions');
  board.homeLayoutMode.value = 'classic';
  await nextTick();
  await vi.advanceTimersByTimeAsync(150);
  const classic = await reload();
  expect(classic.homeLayoutMode.value).toBe('classic');
  classic.homeLayoutMode.value = 'spatial';
  await nextTick();
  const restored = await reload();
  expect(restored.homeLayoutMode.value).toBe('spatial');
  expect(restored.spatialPalette.value).toBe('mint');
  expect(restored.calendarMarkStyle.value).toBe('count');
  expect(restored.spatialWidgets.value.find((w) => w.id === 'clock')).toMatchObject({
    x: 210,
    y: 125,
  });
  expect(restored.spatialWidgets.value.find((w) => w.id === 'actions')?.enabled).toBe(false);
});

it('uses the legacy classic choice until a new choice is saved', async () => {
  localStorage.setItem(legacy, JSON.stringify({ mode: 'classic' }));
  localStorage.setItem(key, '{');
  const board = await reload();
  expect(board.homeLayoutMode.value).toBe('classic');
  board.homeLayoutMode.value = 'spatial';
  await nextTick();
  expect((await reload()).homeLayoutMode.value).toBe('spatial');
});

it('allows switching for the current session if storage is unavailable', async () => {
  vi.spyOn(localStorage, 'setItem').mockImplementation(() => {
    throw new DOMException('QuotaExceededError');
  });
  const board = await reload();
  board.homeLayoutMode.value = 'classic';
  await nextTick();
  expect(board.homeLayoutMode.value).toBe('classic');
  expect(localStorage.getItem(key)).toBeNull();
});
