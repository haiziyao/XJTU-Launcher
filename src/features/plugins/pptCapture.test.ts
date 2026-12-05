// @vitest-environment jsdom
import { describe, expect, it } from 'vitest';
import { pageOrders, reorderFrames } from './PptCaptureView.vue';

describe('capture page reordering', () => {
  it('returns the new order without mutating the source list', () => {
    const frames = ['a', 'b', 'c'];
    expect(reorderFrames(frames, 0, 2)).toEqual(['b', 'c', 'a']);
    expect(reorderFrames(frames, 2, 0)).toEqual(['c', 'a', 'b']);
    expect(frames).toEqual(['a', 'b', 'c']);
  });

  it('keeps the current order for a no-op or out-of-range move', () => {
    expect(reorderFrames(['a', 'b'], 1, 1)).toEqual(['a', 'b']);
    expect(reorderFrames(['a', 'b'], -1, 1)).toEqual(['a', 'b']);
  });
});

describe('capture page order payload', () => {
  it('sends only pages the backend stored, keeping their visible position', () => {
    const frames = [{ pageId: 7 }, { pageId: null }, { pageId: 9 }];
    expect(pageOrders(frames)).toEqual([
      { id: 7, order: 0 },
      { id: 9, order: 2 },
    ]);
  });
});
