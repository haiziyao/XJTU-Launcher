// @vitest-environment jsdom
import { createApp, h, nextTick, ref } from 'vue';
import { expect, it } from 'vitest';
import PageTabs from './PageTabs.vue';

it('opts into group spacing without changing keyboard navigation or other tab bars', async ({
  onTestFinished,
}) => {
  const current = ref('first');
  const root = document.body.appendChild(document.createElement('div'));
  const app = createApp({
    render: () =>
      [true, undefined].map((grouped) =>
        h(PageTabs, {
          grouped,
          label: grouped ? '设置' : '普通页面',
          tabs: [
            { id: 'first', title: '外观' },
            { id: 'last', title: '存储' },
          ],
          modelValue: current.value,
          'onUpdate:modelValue': (id: string) => (current.value = id),
        }),
      ),
  });
  app.mount(root);
  onTestFinished(() => {
    app.unmount();
    root.remove();
  });
  const [settings, other] = root.querySelectorAll('.page-tabs');
  expect(settings.classList.contains('grouped')).toBe(true);
  expect(other.classList.contains('grouped')).toBe(false);
  const [first, last] = settings.querySelectorAll('button');
  first.dispatchEvent(new KeyboardEvent('keydown', { key: 'ArrowLeft' }));
  await nextTick();
  expect(current.value).toBe('last');
  expect(document.activeElement).toBe(last);
  expect(last.getAttribute('aria-selected')).toBe('true');
  expect(first.tabIndex).toBe(-1);
});
