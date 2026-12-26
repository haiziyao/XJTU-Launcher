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
    removeItem: (name: string) => values.delete(name),
  });
});

afterEach(() => {
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
  vi.useRealTimers();
});

it('starts on classic without writing a preference until the user switches', async () => {
  const board = await reload();
  expect(board.homeLayoutMode.value).toBe('classic');
  expect(localStorage.getItem(key)).toBeNull();
  board.homeLayoutMode.value = 'spatial';
  await nextTick();
  expect((await reload()).homeLayoutMode.value).toBe('spatial');
});

it.each(['{', '{}', '{"mode":"unknown"}'])(
  'uses classic for an invalid saved layout %s',
  async (raw) => {
    localStorage.setItem(key, raw);
    expect((await reload()).homeLayoutMode.value).toBe('classic');
  },
);

it('remembers both homepage choices without resetting the board', async () => {
  vi.useFakeTimers();
  const board = await reload();
  board.homeLayoutMode.value = 'spatial';
  await nextTick();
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

it('ignores broken widget positions without losing the other cards or mode', async () => {
  localStorage.setItem(
    key,
    JSON.stringify({
      mode: 'spatial',
      widgets: { actions: { enabled: true, x: 'bad' }, clock: { enabled: true, x: 123, y: 42 } },
    }),
  );
  const board = await reload();
  expect(board.homeLayoutMode.value).toBe('spatial');
  const widget = (id: string) => board.spatialWidgets.value.find((w) => w.id === id);
  expect(widget('actions')).toEqual(board.DEFAULT_SPATIAL_WIDGETS.find((w) => w.id === 'actions'));
  expect(widget('clock')).toMatchObject({ x: 123, y: 42 });
});

it.each(['classic', 'spatial'] as const)(
  'honors the legacy %s choice until a new choice is saved',
  async (mode) => {
    localStorage.setItem(legacy, JSON.stringify({ mode }));
    localStorage.setItem(key, '{');
    const board = await reload();
    expect(board.homeLayoutMode.value).toBe(mode);
    const nextMode = mode === 'classic' ? 'spatial' : 'classic';
    board.homeLayoutMode.value = nextMode;
    await nextTick();
    expect((await reload()).homeLayoutMode.value).toBe(nextMode);
  },
);

it('keeps the selected mode when resetting the layout and immediately reopening', async () => {
  vi.useFakeTimers();
  localStorage.setItem(
    key,
    JSON.stringify({ mode: 'spatial', widgets: { actions: { enabled: false, x: 50, y: 30 } } }),
  );
  const board = await reload();
  board.resetSpatialLayout();
  const restored = await reload();
  expect(restored.homeLayoutMode.value).toBe('spatial');
  expect(restored.spatialWidgets.value).toEqual(board.DEFAULT_SPATIAL_WIDGETS);
});

it('keeps the switch usable when storage access is denied', async () => {
  vi.spyOn(localStorage, 'getItem').mockImplementation(() => {
    throw new DOMException('SecurityError');
  });
  vi.spyOn(localStorage, 'setItem').mockImplementation(() => {
    throw new DOMException('QuotaExceededError');
  });
  const board = await reload();
  expect(board.homeLayoutMode.value).toBe('classic');
  board.homeLayoutMode.value = 'spatial';
  await nextTick();
  expect(board.homeLayoutMode.value).toBe('spatial');
  expect(localStorage.setItem).toHaveBeenCalled();
});
