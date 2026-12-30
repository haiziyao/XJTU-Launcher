// @vitest-environment jsdom
import { createApp, nextTick } from 'vue';
import { afterEach, expect, it, vi } from 'vitest';
import { bridge } from '../../../../../shared/bridge';
import ReservationDialog from './ReservationDialog.vue';
vi.mock('../../../../../shared/bridge', () => ({
  bridge: { libraryPrepare: vi.fn(), libraryConfirm: vi.fn(), schoolQuery: vi.fn() },
}));
let dispose: () => void;
afterEach(() => {
  dispose();
  vi.resetAllMocks();
});
async function preview() {
  const root = document.createElement('div');
  const app = createApp(ReservationDialog);
  const dialog = app.mount(root) as InstanceType<typeof ReservationDialog>;
  dispose = () => app.unmount();
  vi.mocked(bridge.libraryPrepare).mockResolvedValue({
    previewId: 'preview',
    review: { label: '预约', action: 'book', areaName: '阅览区', seat: '001', reservation: null },
  });
  dialog.prepare({ floor: 'first', area: 'east', id: '001', mate: '002' });
  await vi.waitFor(() =>
    expect(document.querySelector('.dialog-card')?.textContent).toContain('确认预约'),
  );
  expect(bridge.libraryPrepare).toHaveBeenCalledWith({
    type: 'seat',
    floor: 'first',
    area: 'east',
    seat: '001',
  });
  expect(bridge.libraryConfirm).not.toHaveBeenCalled();
  return document.querySelector<HTMLButtonElement>('.dialog-foot .primary')!;
}
it('closing a preview does not submit anything', async () => {
  await preview();
  document.querySelector<HTMLButtonElement>('.dialog-foot button')!.click();
  await nextTick();
  expect(document.querySelector('.dialog-card')).toBeNull();
  expect(bridge.libraryConfirm).not.toHaveBeenCalled();
});
it('sends only one confirmation, even if a double-click is followed by a timeout', async () => {
  const confirm = await preview();
  vi.mocked(bridge.libraryConfirm).mockRejectedValue(new Error('超时'));
  confirm.click();
  confirm.click();
  await vi.waitFor(() =>
    expect(document.querySelector('[role=alert]')?.textContent).toContain('超时'),
  );
  expect(bridge.libraryConfirm).toHaveBeenCalledExactlyOnceWith('preview', true);
  expect(document.querySelector('.dialog-foot .primary')).toBeNull();
  expect(document.body.textContent).not.toContain('当前没有预约');
});
