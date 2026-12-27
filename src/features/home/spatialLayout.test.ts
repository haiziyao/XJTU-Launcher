import { expect, it } from 'vitest';
import { placeSpatialWidget, spatialPositions } from './spatialLayout';
import { DEFAULT_SPATIAL_WIDGETS, type SpatialWidgetId } from './useHomeLayout';

it('keeps all twelve default cards visible and separate at the minimum size and layout boundaries', () => {
  for (const width of [900, 1000, 1001, 1120]) {
    for (const height of [640, 735, 736, 760]) {
      const narrow = width <= 1000;
      const short = height <= 735;
      const calendar = short ? 299 : 339; // Six weeks with the legend.
      const dock = narrow ? 324 : 344;
      const deadline = 119.75; // Chromium with Windows text metrics and a countdown.
      const positions = spatialPositions(width, height, calendar, dock, deadline);
      const agenda = positions.todayAgenda.y;
      const sizes: Record<SpatialWidgetId, [number, number]> = {
        nav: [narrow ? 224 : 246, 353],
        art: [312, short ? 112 : 140],
        hero: [312, short ? 201 : 247],
        dock: [dock, 54],
        actions: [158, 36],
        clock: [212, short ? 92 : 104],
        calendar: [narrow ? 270 : 290, calendar],
        todayAgenda: [narrow ? 270 : 290, height / 2 - agenda - 16],
        nextCourse: [narrow ? 224 : 230, 98],
        urgentDdl: [244, deadline],
        semesterBar: [264, 56],
        noticeOrb: [46, 46],
      };
      const cards = DEFAULT_SPATIAL_WIDGETS.map(({ id }) => {
        const { x, y } = positions[id];
        const [w, h] = sizes[id];
        return { id, x, y, right: x + w, bottom: y + h };
      });
      for (const [index, a] of cards.entries()) {
        const label = [width, height, a.id].join(' ');
        expect(
          Math.min(a.x + width / 2, a.y + height / 2, width / 2 - a.right, height / 2 - a.bottom),
          label,
        ).toBeGreaterThanOrEqual(16);
        for (const b of cards.slice(index + 1)) {
          const dx = Math.max(a.x - b.right, b.x - a.right);
          const dy = Math.max(a.y - b.bottom, b.y - a.bottom);
          expect(Math.max(dx, dy), label + ' ' + b.id).toBeGreaterThanOrEqual(8);
        }
      }
      expect(agenda - positions.calendar.y - calendar).toBe(12);
      expect(positions.semesterBar.y - positions.urgentDdl.y - deadline).toBeGreaterThanOrEqual(12);
    }
  }
});

it('centres shorter docks, follows changing calendar heights and leaves custom coordinates untouched', () => {
  const small = spatialPositions(900, 640, 237, 216, 98);
  const wide = spatialPositions(1120, 760, 303, 344, 118);
  expect(small.dock.x + 108).toBe(small.hero.x + 156);
  expect(small.todayAgenda.y).toBe(small.calendar.y + 237 + 12);
  const stored = { ...DEFAULT_SPATIAL_WIDGETS.find((w) => w.id === 'art')!, enabled: false };
  expect(placeSpatialWidget(stored, small.art)).toMatchObject({ enabled: false, x: -178, y: -304 });
  expect(placeSpatialWidget(stored, wide.art)).toMatchObject({ enabled: false, x: -156, y: -332 });
  expect(stored).toMatchObject({ x: -155, y: -332 });
  const custom = { ...stored, y: -222 };
  expect(placeSpatialWidget(custom, small.art)).toBe(custom);
  expect(placeSpatialWidget(custom, wide.art)).toBe(custom);
});
