// @vitest-environment jsdom
import { createApp, h } from 'vue';
import { expect, it, vi } from 'vitest';

it('staggers card entrance without delaying hover, press or return', async ({ onTestFinished }) => {
  // Motion captures requestAnimationFrame on import. Run its actual spring on a virtual clock.
  vi.useFakeTimers();
  onTestFinished(() => {
    vi.useRealTimers();
  });
  const { default: FloatingCard } = await import('./FloatingCard.vue');
  const root = document.body.appendChild(document.createElement('div'));
  const app = createApp({
    render: () =>
      [0, 10].map((order) =>
        h(FloatingCard, {
          id: String(order),
          label: String(order),
          x: 0,
          y: 0,
          order,
        }),
      ),
  });
  app.mount(root);
  onTestFinished(() => {
    app.unmount();
    root.remove();
  });
  const [first, last] = root.querySelectorAll<HTMLElement>('.floating-motion');
  const advance = (ms: number) => vi.advanceTimersByTimeAsync(ms);
  await advance(200);
  expect(Number(first.style.opacity)).toBeGreaterThan(0);
  expect(last.style.opacity).toBe('0');
  await advance(1100);
  expect(last.style.opacity).toBe('1');

  const move = async (type: string) => {
    const before = last.style.transform;
    last.dispatchEvent(new PointerEvent(type, { pointerType: 'mouse', button: 0, bubbles: true }));
    await advance(96);
    expect(last.style.transform, type).not.toBe(before);
    await advance(900);
  };
  await move('pointerenter');
  const hovered = last.style.transform;
  expect(hovered).toContain('translateY(-3px)');
  await move('pointerdown');
  expect(last.style.transform).toContain('scale(0.96)');
  await move('pointerup');
  expect(last.style.transform).toBe(hovered);
  await move('pointerleave');
  expect(last.style.transform).toBe('none');
});
