import type { LibrarySeat, LibrarySeats } from '../../../../../types';

export interface Place {
  floor: string;
  area: string;
}
export interface Choice extends Place {
  id: string;
  mate?: string;
  detail?: string;
}
export interface MapSeat {
  id: string;
  description: string;
  alongside: string[];
  opposite?: string;
}
export interface Room extends Place {
  number: number;
  name: string;
  seats: MapSeat[];
}
export interface Snapshot extends Place, LibrarySeats {
  until: number;
}
export type View = '2d' | '3d' | 'list';
export const sameRoom = (a: Place, b: Place) => a.floor === b.floor && a.area === b.area;
export const freeCodes = (rows: LibrarySeat[]) => rows.filter((s) => s.free).map((s) => s.id);
export function available(s: Snapshot | undefined, choice: Choice, now = Date.now()) {
  return (
    !!s &&
    s.until > now &&
    sameRoom(s, choice) &&
    [choice.id, choice.mate].every(
      (code) => code === undefined || s.seats.some((row) => row.id === code && row.free),
    )
  );
}
// Prefix matching is for navigation only. Never pad or rewrite a school ID in a request.
export function matches(rooms: Room[], value: string, current: Place) {
  const input = value.normalize('NFKC').trim().toUpperCase();
  if (!input) return [];
  const rank = (r: Room) => (sameRoom(current, r) ? 0 : r.floor === current.floor ? 1 : 2);
  const hits = rooms
    .flatMap((r) =>
      r.seats
        .filter((s) => s.id.toUpperCase().startsWith(input))
        .map((s) => ({
          floor: r.floor,
          area: r.area,
          name: r.name,
          id: s.id,
          score: rank(r) + (s.id.toUpperCase() === input ? 0 : 3),
        })),
    )
    .sort((a, b) => a.score - b.score || a.id.localeCompare(b.id));
  return hits.slice(0, 12);
}

export function liveSnapshot(where: Place, data: LibrarySeats): Snapshot {
  if (
    data.area !== where.area ||
    !Array.isArray(data.seats) ||
    data.seats.some((s) => !s.id || typeof s.free !== 'boolean') ||
    new Set(data.seats.map((s) => s.id)).size !== data.seats.length
  )
    throw new Error('返回的座位与分区不一致，请刷新后重试');
  return { ...where, seats: data.seats, stats: data.stats ?? [], until: Date.now() + 30000 };
}

// No persistent cache. A shared in-flight read is scoped to this view and the
// exact floor + area. Invalidating prevents stale A → B → A replies from winning.
export class Vacancies {
  private cache = new Map<string, Snapshot>();
  private pending = new Map<string, Promise<Snapshot>>();
  constructor(private readonly load: (area: string) => Promise<LibrarySeats>) {}
  clear() {
    this.cache.clear();
    this.pending.clear();
  }
  async get(place: Place, force = false) {
    const key = JSON.stringify([place.floor, place.area]);
    const cached = this.cache.get(key);
    if (!force && cached && cached.until > Date.now() + 500) return cached;
    const flight = this.pending.get(key);
    if (!force && flight) return flight;
    this.cache.delete(key);
    const request = this.load(place.area)
      .then((data) => {
        if (this.pending.get(key) !== request) throw new Error('分区已更新，请重新选座');
        const result = liveSnapshot({ floor: place.floor, area: place.area }, data);
        this.cache.set(key, result);
        return result;
      })
      .finally(() => {
        if (this.pending.get(key) === request) this.pending.delete(key);
      });
    this.pending.set(key, request);
    return request;
  }
}
