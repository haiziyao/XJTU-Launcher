import { computed, ref, shallowRef, onMounted, onBeforeUnmount, watch } from 'vue';
import { bridge } from '../../../../../shared/bridge';
import type { LibraryAreas, LibraryFloor, LibrarySeats, SchoolQuery } from '../../../../../types';
import type SeatMap from '../../../widgets/SeatMap.vue';
import {
  available,
  freeCodes,
  matches,
  sameRoom,
  Vacancies,
  type Snapshot,
  type View,
  type Room,
  type Choice,
  type Place,
} from './seats';

declare const __SEAT_MAP__: boolean;
const query = <T>(q: SchoolQuery) => bridge.schoolQuery(q, undefined, true) as Promise<T>;
export const message = (error: unknown) => (error instanceof Error ? error.message : String(error));
export const preferences = [
  { id: 'quiet', title: '周围人少', hint: '优先避开邻座、对面和附近有人坐的位置' },
  { id: 'near', title: '离南门近', hint: '优先选择离南门较近的座位' },
  { id: 'balanced', title: '综合推荐', hint: '兼顾距离和周围人数' },
];
export function useSeatBrowser() {
  const renderer = ref<InstanceType<typeof SeatMap>>();
  const enabled = ref(__SEAT_MAP__);
  const rooms = shallowRef<Room[]>([]);
  const floors = shallowRef<LibraryFloor[]>([]);
  const floor = ref(''),
    area = ref(''),
    all = ref(false),
    whole = ref(false);
  const choice = shallowRef<Choice>();
  const view = ref<View>(enabled.value ? '2d' : 'list');
  const error = ref(''),
    mapWarning = ref(''),
    loading = ref(false),
    ranking = ref(false);
  const search = ref('');
  const size = ref('1'),
    mode = ref('quiet');
  const directory = shallowRef<LibraryAreas>();
  const stats = shallowRef<LibrarySeats['stats']>([]);
  const live = shallowRef<Snapshot>();
  const current = computed(() => floors.value.find((f) => f.code === floor.value));
  const campus = computed(() => current.value?.campus ?? '');
  const campuses = computed(() =>
    [...new Set(floors.value.map((f) => f.campus))].map((value) => ({
      value,
      label: value === '创新港' ? value : value + '校区',
    })),
  );
  const levels = computed(() => floors.value.filter((f) => f.campus === campus.value));
  const maps = computed(() =>
    rooms.value.filter((r) => levels.value.some((f) => f.code === r.floor)),
  );
  const localRooms = computed(() => maps.value.filter((r) => r.floor === floor.value));
  const active = computed(() => localRooms.value.find((r) => r.area === area.value));
  const position = computed(() => ({ floor: floor.value, area: area.value }));
  const mappedSeat = computed(() => active.value?.seats.find((s) => s.id === choice.value?.id));
  const canMap = computed(
    () =>
      !!localRooms.value.length &&
      (!area.value || !!active.value) &&
      (!choice.value || !!mappedSeat.value),
  );
  const tabs = computed(() => [
    ...(maps.value.length ? [{ id: 'all', title: '总览' }] : []),
    ...levels.value.map((f) => ({ id: f.code, title: f.name.replace(/\s*层$/, 'F') })),
  ]);
  const areaRows = computed(() => {
    const rows =
      directory.value?.areas ?? localRooms.value.map((r) => ({ code: r.area, name: r.name }));
    return rows.map((r) => {
      const stat = stats.value.find((s) => s.code === r.code);
      return {
        ...r,
        name: localRooms.value.find((x) => x.area === r.code)?.name ?? r.name,
        total: stat?.total,
        free: stat?.free,
      };
    });
  });
  const name = computed(
    () =>
      areaRows.value.find((r) => r.code === area.value)?.name ?? active.value?.name ?? area.value,
  );
  const bookable = computed(() => !!choice.value && available(live.value, choice.value));
  const hits = computed(() => {
    if (!search.value.trim()) return [];
    const term = search.value.normalize('NFKC').trim().toUpperCase();
    const fromMap = matches(maps.value, term, position.value);
    const fromList = (live.value?.seats ?? [])
      .filter(
        (s) =>
          s.id.toUpperCase().startsWith(term) &&
          !fromMap.some((h) => sameRoom(h, position.value) && h.id === s.id),
      )
      .map((s) => ({ ...position.value, name: name.value, id: s.id }));
    return [...fromMap, ...fromList].slice(0, 12);
  });
  const scene = computed(() => {
    if (view.value === 'list' || !canMap.value) return null;
    return {
      ...position.value,
      number: localRooms.value[0].number,
      view: view.value,
      all: all.value,
      whole: whole.value,
      id: choice.value?.id,
      mate: choice.value?.mate,
      free: live.value ? freeCodes(live.value.seats) : undefined,
    };
  });
  let version = 0,
    rankId = 0,
    disposed = false;
  let refreshTimer: ReturnType<typeof setTimeout>, rankTimer: ReturnType<typeof setTimeout>;
  let recommendations: Choice[] = [];
  const cache = new Vacancies((area) => query<LibrarySeats>({ type: 'librarySeats', area }));
  function cancelRank() {
    ++rankId;
    ranking.value = false;
    clearTimeout(rankTimer);
  }
  function clearLive() {
    clearTimeout(refreshTimer);
    live.value = undefined;
  }
  function invalidate() {
    ++version;
    cancelRank();
    clearLive();
    cache.clear();
    renderer.value?.send('clear');
    recommendations = [];
    stats.value = [];
    loading.value = false;
  }
  function alignView() {
    if (!floor.value) return;
    if (!enabled.value || (!canMap.value && rooms.value.length)) view.value = 'list';
  }
  function mapReady(data: Room[]) {
    rooms.value = data;
    alignView();
  }
  function mapFailed(reason: string) {
    enabled.value = false;
    rooms.value = [];
    view.value = 'list';
    mapWarning.value = reason;
    cancelRank();
    if (!area.value && directory.value?.areas.length) void openArea(directory.value.areas[0].code);
  }
  function viewAs(value: string) {
    if (value === 'list') {
      view.value = 'list';
      if (!area.value && areaRows.value.length) void openArea(areaRows.value[0].code);
    } else if (canMap.value && (value === '2d' || value === '3d')) view.value = value;
  }
  function no3d() {
    viewAs('2d');
    mapWarning.value = '3D 加载失败，已切回 2D。';
  }
  async function readFloor(code: string) {
    const data = await query<LibraryAreas>({ type: 'libraryAreas', floor: code });
    if (data.floor !== code || !Array.isArray(data.areas))
      throw new Error('学校返回的楼层与请求不一致');
    return data;
  }
  async function navigate(place: Place, selected?: Choice, force = false) {
    if (disposed || !floors.value.some((f) => f.code === place.floor)) return;
    cancelRank();
    const own = ++version;
    const previous = campus.value;
    const same = floor.value === place.floor;
    const existing = same && !force && directory.value;
    const previousLive = live.value;
    const reuse =
      existing &&
      previousLive &&
      sameRoom(previousLive, place) &&
      previousLive.until > Date.now() + 500;
    clearTimeout(refreshTimer);
    if (!reuse) live.value = undefined;
    if (!force) {
      search.value = '';
      whole.value = false;
    }
    error.value = '';
    all.value = false;
    floor.value = place.floor;
    area.value = place.area;
    choice.value = selected;
    if (previous !== campus.value) {
      cache.clear();
      renderer.value?.send('clear');
      recommendations = [];
      view.value = enabled.value && (!rooms.value.length || maps.value.length) ? '2d' : 'list';
    }
    if (!existing) {
      directory.value = undefined;
      stats.value = [];
    }
    alignView();
    loading.value = true;
    try {
      const data = existing || (await readFloor(place.floor));
      if (own !== version) return;
      directory.value = data;
      if (!existing) stats.value = data.stats ?? [];
      if (!place.area && view.value === 'list' && data.areas.length)
        area.value = data.areas[0].code;
      if (!area.value) return;
      alignView();
      if (!data.areas.some((a) => a.code === area.value))
        throw new Error('学校未返回该阅览区，暂时无法选座。');
      const loc = position.value;
      const result = reuse ? previousLive : await cache.get(loc, force);
      if (own !== version) return;
      live.value = result;
      const count = {
        code: loc.area,
        total: result.seats.length,
        free: freeCodes(result.seats).length,
      };
      const counts = new Map(stats.value.map((s) => [s.code, s]));
      for (const stat of result.stats)
        if (data.areas.some((a) => a.code === stat.code)) counts.set(stat.code, stat);
      counts.set(loc.area, count);
      stats.value = [...counts.values()];
      if (selected && !available(result, selected)) {
        if (
          selected.detail ||
          selected.mate ||
          (previousLive && available(previousLive, selected, 0))
        ) {
          choice.value = undefined;
          error.value = '所选座位的空闲状态已变化，请重新选择。';
        } else if (!result.seats.some((s) => s.id === selected.id))
          error.value = '学校未返回此座号，无法预约。';
      }
      refreshTimer = setTimeout(
        () => {
          if (own !== version || document.hidden) return;
          // A full-library search may still be in progress. Expire the current
          // view without aborting that search or reusing the old vacancy data.
          if (ranking.value) {
            clearLive();
            stats.value = [];
          } else void refresh();
        },
        Math.max(0, result.until - Date.now()),
      );
    } catch (e) {
      if (own === version) {
        clearLive();
        error.value = message(e);
        stats.value = [];
      }
    } finally {
      if (own === version) loading.value = false;
    }
  }
  async function start() {
    const own = ++version;
    loading.value = true;
    error.value = '';
    try {
      const options = await query<LibraryFloor[]>({ type: 'libraryFloors' });
      if (own !== version) return;
      if (!options.length) throw new Error('没有可查询的图书馆楼层');
      floors.value = options;
      await navigate({ floor: options[0].code, area: '' });
    } catch (e) {
      if (own === version) {
        loading.value = false;
        error.value = message(e);
      }
    }
  }
  function level(code: string) {
    if (code === 'all') {
      if (view.value === 'list') view.value = '2d';
      invalidate();
      choice.value = undefined;
      area.value = '';
      search.value = '';
      all.value = true;
      error.value = '';
      return;
    }
    if (levels.value.some((f) => f.code === code)) void navigate({ floor: code, area: '' });
  }
  function changeCampus(value: string) {
    const next = floors.value.find((f) => f.campus === value);
    if (next) void navigate({ floor: next.code, area: '' });
  }
  function openArea(code: string) {
    return navigate({ floor: floor.value, area: code });
  }
  function mapArea(place: Place) {
    if (localRooms.value.some((r) => sameRoom(r, place))) void openArea(place.area);
  }
  function mapFloor(number: number) {
    const room = maps.value.find((r) => r.number === number);
    if (room) level(room.floor);
  }
  function select(item: Choice) {
    const r = maps.value.find((r) => sameRoom(r, item));
    if (
      !r?.seats.some((s) => s.id === item.id) &&
      !(sameRoom(item, position.value) && live.value?.seats.some((s) => s.id === item.id))
    )
      return;
    void navigate(
      { floor: item.floor, area: item.area },
      { floor: item.floor, area: item.area, id: item.id },
    );
  }
  function enter() {
    const exact = hits.value.filter(
      (s) => s.id.toUpperCase() === search.value.normalize('NFKC').trim().toUpperCase(),
    );
    if (exact.length === 1) select(exact[0]);
    else if (hits.value.length === 1) select(hits.value[0]);
  }
  function refresh() {
    if (!floors.value.length) return start();
    if (all.value) {
      level('all');
      renderer.value?.send('reset');
      return;
    }
    return navigate(position.value, choice.value, true);
  }
  function back() {
    if (choice.value) void openArea(area.value);
    else if (area.value || all.value) level(floor.value);
  }
  async function recommend(local: boolean) {
    const requested = local ? maps.value.filter((r) => sameRoom(r, position.value)) : maps.value;
    if (disposed || !requested.length || !renderer.value) return;
    cancelRank();
    const seq = rankId;
    ranking.value = true;
    error.value = '';
    recommendations = [];
    const entries = [];
    try {
      const directories = new Map<string, LibraryAreas>();
      for (const r of requested) {
        if (seq !== rankId) return;
        if (!directories.has(r.floor)) {
          const d = await readFloor(r.floor);
          if (seq !== rankId) return;
          directories.set(r.floor, d);
        }
        if (!directories.get(r.floor)?.areas.some((a) => a.code === r.area)) continue;
        const snapshot = await cache.get(r);
        if (seq !== rankId) return;
        entries.push({
          floor: r.floor,
          area: r.area,
          free: freeCodes(snapshot.seats),
          until: snapshot.until,
        });
      }
      const fresh = entries
        .filter((x) => x.until > Date.now())
        .map(({ floor, area, free }) => ({ floor, area, free }));
      if (!fresh.length) throw new Error('没有可核实的分区空座，请刷新后重试。');
      renderer.value?.send('rank', {
        seq,
        entries: fresh,
        mode: mode.value,
        size: Number(size.value),
      });
      rankTimer = setTimeout(() => {
        if (seq === rankId) {
          cancelRank();
          error.value = '选座计算超时，请重试。';
        }
      }, 6000);
    } catch (e) {
      if (seq === rankId) {
        cancelRank();
        error.value = message(e);
      }
    }
  }
  function ranked(seq: number, choices: Choice[]) {
    if (seq !== rankId || !ranking.value) return;
    cancelRank();
    recommendations = choices.filter((c) =>
      maps.value.some((r) => sameRoom(c, r) && r.seats.some((s) => s.id === c.id)),
    );
    next();
  }
  function next() {
    const pick = recommendations.shift();
    if (!pick) {
      error.value = '暂无更多符合偏好的座位，请调整偏好后重试。';
      return;
    }
    void navigate({ floor: pick.floor, area: pick.area }, pick);
  }
  function visibility() {
    if (document.hidden) invalidate();
    else void refresh();
  }
  watch(view, () => {
    search.value = '';
  });
  onMounted(() => {
    document.addEventListener('visibilitychange', visibility);
    void start();
  });
  onBeforeUnmount(() => {
    disposed = true;
    invalidate();
    document.removeEventListener('visibilitychange', visibility);
  });
  return {
    renderer,
    enabled,
    rooms,
    view,
    scene,
    current,
    campus,
    campuses,
    levels,
    tabs,
    position,
    areaRows,
    active,
    canMap,
    all,
    whole,
    name,
    choice,
    mappedSeat,
    bookable,
    live,
    hits,
    mode,
    size,
    search,
    loading,
    error,
    mapWarning,
    ranking,
    mapReady,
    mapFailed,
    mapArea,
    mapFloor,
    no3d,
    viewAs,
    level,
    changeCampus,
    openArea,
    select,
    enter,
    refresh,
    back,
    recommend,
    ranked,
    next,
    cancelRank,
    invalidate,
  };
}
