// @vitest-environment jsdom
import { createApp, nextTick } from 'vue';
import { afterEach, expect, it, vi } from 'vitest';
import { loadLmsTodos } from '../../campusOverview';
import { bridge } from '../../../../shared/bridge';
import CampusTodos from './CampusTodos.vue';

vi.mock('../../campusOverview', () => ({ loadLmsTodos: vi.fn() }));
vi.mock('../../../../shared/cache', () => ({ applyCached: vi.fn() }));
vi.mock('../../../../shared/bridge', () => ({
  bridge: { schoolQuery: vi.fn(async () => ({ rows: [] })), openUrl: vi.fn() },
}));

const semester = '2026-2027 秋季学期';
let dispose: (() => void) | undefined;
afterEach(() => {
  dispose?.();
  dispose = undefined;
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
});

async function mountTodos() {
  vi.spyOn(Date, 'now').mockReturnValue(Date.parse('2026-12-27T16:00:00+08:00'));
  vi.mocked(loadLmsTodos).mockResolvedValue({
    semester,
    partial: false,
    failures: [],
    items: ['2026-12-27T19:00:09+08:00', '2026-12-26T08:00:00Z', ''].map((end, i) => ({
      id: i + 1,
      title: ['矩阵运算', '实验报告', '阅读材料'][i],
      end,
      semester,
      course: '线性代数',
      courseCode: 'DEMO',
      courseId: 1,
      locked: false,
      state: i === 1 ? 'overdue' : 'todo',
    })),
  });
  const root = document.createElement('div');
  const app = createApp(CampusTodos);
  app.mount(root);
  dispose = () => app.unmount();
  await vi.waitFor(() => expect(root.querySelectorAll('.cv-tr')).toHaveLength(3));
  return root;
}

it('shows one countdown and preserves the original timestamp and submission destination', async () => {
  const root = await mountTodos();
  for (const [title, countdown, end] of [
    ['矩阵运算', '还剩 3 小时', '2026-12-27 19:00:09'],
    ['实验报告', '已逾期 1 天', '2026-12-26T08:00:00Z'],
    ['阅读材料', '没有截止时间', '—'],
  ]) {
    const row = [...root.querySelectorAll<HTMLButtonElement>('.cv-tr')].find((el) =>
      el.textContent?.includes(title),
    )!;
    row.click();
    await nextTick();
    expect(row.getAttribute('aria-pressed')).toBe('true');
    expect(row.querySelector('.cv-ellip')?.getAttribute('title')).toBe(title);
    const detail = root.querySelector('.cv-detail')!;
    expect(detail.querySelector('h3')?.textContent).toBe(title);
    const label = detail.querySelector('h3 + div')?.textContent;
    expect(label).toContain(countdown);
    expect(label).not.toMatch(/还剩\s*(还剩|已逾期)/);
    const time = detail.querySelector('dd:last-child')!;
    expect(time.textContent).toBe(end);
    if (title === '矩阵运算') expect(time.getAttribute('title')).toBe('2026-12-27T19:00:09+08:00');
  }
  root.querySelector<HTMLButtonElement>('.cv-foot button')!.click();
  expect(bridge.openUrl).toHaveBeenCalledWith('https://lms.xjtu.edu.cn');
});

it('responds to the measured column widths and keeps selection when only the rail moves', async () => {
  let resize: (entries: { target: Element; contentRect: { width: number } }[]) => void;
  const disconnect = vi.fn();
  vi.stubGlobal(
    'ResizeObserver',
    class {
      constructor(fn: typeof resize) {
        resize = fn;
      }
      observe() {}
      disconnect = disconnect;
    },
  );
  const root = await mountTodos();
  const columns = root.querySelector('.todo-columns')!;
  const center = root.querySelector('.cv-center')!;
  const selected = root.querySelector('.cv-tr[aria-pressed=true]');
  for (const [width, centerWidth] of [
    [680, 280],
    [679, 523],
    [532, 376],
    [912, 424],
    [910, 423],
  ]) {
    resize!([
      { target: columns, contentRect: { width } },
      { target: center, contentRect: { width: centerWidth } },
    ]);
    await nextTick();
    expect(columns.classList.contains('stacked')).toBe(width < 680);
    expect(center.classList.contains('compact')).toBe(centerWidth < 424);
    expect(center.querySelectorAll('.cv-thead span')).toHaveLength(centerWidth < 424 ? 2 : 3);
    expect(root.querySelector('.cv-tr[aria-pressed=true]')).toBe(selected);
    expect(root.querySelector('.cv-foot button')).not.toBeNull();
  }
  dispose!();
  dispose = undefined;
  expect(disconnect).toHaveBeenCalledOnce();
});
