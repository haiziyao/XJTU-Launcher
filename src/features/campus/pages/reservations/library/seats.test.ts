import { expect, it, vi } from 'vitest';
import { available, liveSnapshot, matches, Vacancies, type Room } from './seats';
import type { LibrarySeats } from '../../../../../types';
const here = { floor: 'first', area: 'east' };
const other = { floor: 'second', area: 'west' };
const payload = (): LibrarySeats => ({
  area: here.area,
  seats: [
    { id: '001', free: true },
    { id: '002', free: false },
  ],
  stats: [],
});
const room = (place: typeof here, ids: string[]): Room => ({
  ...place,
  name: place.area,
  number: 1,
  seats: ids.map((id) => ({ id, description: '', alongside: [] })),
});
it('keeps identical seat codes in different rooms separate, preferring exact matches', () => {
  const hits = matches([room(other, ['001']), room(here, ['0011', '001'])], '００１', here);
  expect(hits.map((h) => [h.id, h.area])).toEqual([
    ['001', 'east'],
    ['001', 'west'],
    ['0011', 'east'],
  ]);
  expect(matches([room(other, ['001'])], '1', here)).toEqual([]);
});
it('requires the entire group to be free in the exact room before expiry', () => {
  const result = liveSnapshot(here, payload());
  const seat = { ...here, id: '001' };
  expect(available(result, seat, result.until - 1)).toBe(true);
  expect(available(result, seat, result.until)).toBe(false);
  expect(available(result, { ...seat, floor: other.floor })).toBe(false);
  expect(available(result, { ...seat, area: other.area })).toBe(false);
  expect(available(result, { ...seat, mate: '002' })).toBe(false);
  expect(available(result, { ...seat, id: '1' })).toBe(false);
});
it('rejects a mismatched area and duplicate IDs', () => {
  expect(() => liveSnapshot(other, payload())).toThrow();
  const data = payload();
  data.seats[1].id = data.seats[0].id;
  expect(() => liveSnapshot(here, data)).toThrow();
});
it('shares concurrent reads and never restores a stale reply after invalidation', async () => {
  let release!: (r: LibrarySeats) => void;
  const load = vi
    .fn(async () => payload())
    .mockImplementationOnce(
      () =>
        new Promise((r) => {
          release = r;
        }),
    );
  const cache = new Vacancies(load);
  const pending = Promise.allSettled([cache.get(here), cache.get(here)]);
  expect(load).toHaveBeenCalledTimes(1);
  cache.clear();
  const current = await cache.get(here);
  release(payload());
  expect((await pending).map((p) => p.status)).toEqual(['rejected', 'rejected']);
  expect(await cache.get(here)).toBe(current);
  expect(load).toHaveBeenCalledTimes(2);
  await cache.get(here, true);
  expect(load).toHaveBeenCalledTimes(3);
});
it('never falls back to a cached vacancy after a refresh failure', async () => {
  const load = vi.fn(async () => payload());
  const cache = new Vacancies(load);
  await cache.get(here);
  load.mockRejectedValue(new Error('offline'));
  await expect(cache.get(here, true)).rejects.toThrow('offline');
  await expect(cache.get(here)).rejects.toThrow('offline');
  expect(load).toHaveBeenCalledTimes(3);
});
