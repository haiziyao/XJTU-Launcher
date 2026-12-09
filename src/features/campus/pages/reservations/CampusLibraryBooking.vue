<script setup lang="ts">
import { computed, onMounted, ref } from 'vue';
import { CalendarClock, DoorOpen } from 'lucide-vue-next';
import CampusHeaderSlot from '../../widgets/CampusHeaderSlot.vue';
import InlineAlert from '../../../../components/ui/InlineAlert.vue';
import SeatMap from '../../widgets/SeatMap.vue';
import { bridge } from '../../../../shared/bridge';
import { siteQuery } from '../../campusSession';
import { cacheName } from '../../../../shared/cache';
import type {
  LibraryArea,
  LibraryAreas,
  LibraryFloor,
  LibrarySeat,
  LibrarySeats,
  SchoolQuery,
} from '../../../../types';

/**
 * 图书馆预约 (layout v2): floors and areas on the left, the live seat map in the
 * centre, the current reservation and its actions on the right. Booking,
 * switching seats and check-in/leave/return are writes: the first click only
 * previews, the second one submits. A write is never retried automatically.
 */
interface ReservationAction {
  kind: string;
  label: string;
}
interface Reservation {
  area: string;
  seat: string;
  status: string;
  reserveId: string;
  actions: ReservationAction[];
}
interface ReservationsPayload {
  reservation: Reservation | null;
}
interface WriteResult {
  ok?: boolean;
  preview?: boolean;
  action?: string;
  message?: string;
  reservation?: Reservation | null;
}
type Pending =
  | { kind: 'book'; seat: string; label: string }
  | { kind: 'change'; seat: string; label: string }
  | { kind: 'action'; actionKind: string; label: string };

// These methods and the query variant are added by the wiring step; the casts
// keep this file type-checkable until that lands (see the hand-off report).
const bookingBridge = bridge as typeof bridge & {
  libraryBook(input: { seat: string; area: string; confirm: boolean }): Promise<WriteResult>;
  libraryChange(input: { seat: string; area: string; confirm: boolean }): Promise<WriteResult>;
  libraryAction(input: { kind: string; reserveId: string; confirm: boolean }): Promise<WriteResult>;
};
const reservationsQuery = { type: 'libraryReservations' } as unknown as SchoolQuery;

const floors = ref<LibraryFloor[]>([]);
const campus = ref('');
const floor = ref('');
const areas = ref<LibraryArea[]>([]);
const area = ref('');
const seats = ref<LibrarySeat[]>([]);
const stats = ref<{ code: string; total: number; free: number }[]>([]);
const selectedSeat = ref('');
const reservation = ref<Reservation | null>(null);
const loading = ref(false);
const resLoading = ref(true);
const busy = ref(false);
const error = ref('');
const notice = ref('');
const stage = ref<'idle' | 'confirm'>('idle');
const pending = ref<Pending | null>(null);

const campuses = computed(() => [...new Set(floors.value.map((item) => item.campus))]);
const campusOptions = computed(() => campuses.value.map((name) => ({ value: name, label: name })));
const floorOptions = computed(() =>
  floors.value
    .filter((item) => item.campus === campus.value)
    .map((item) => ({ value: item.code, label: item.name })),
);
const floorName = computed(
  () => floors.value.find((item) => item.code === floor.value)?.name ?? '',
);
const areaName = computed(() => areas.value.find((item) => item.code === area.value)?.name ?? '');
const areaRows = computed(() => {
  const map = new Map(stats.value.map((entry) => [entry.code, entry]));
  return areas.value
    .map((item) => {
      const stat = map.get(item.code);
      const total = stat?.total ?? 0;
      const free = stat?.free ?? 0;
      return {
        code: item.code,
        name: item.name,
        total,
        free,
        ratio: total ? free / total : 0,
      };
    })
    .sort(
      (left, right) =>
        right.ratio - left.ratio || left.name.localeCompare(right.name, 'zh-Hans-CN'),
    );
});
const current = computed(() => areaRows.value.find((row) => row.code === area.value) ?? null);
const subtitle = computed(() => [campus.value, floorName.value].filter(Boolean).join(' · '));
const sameAsReserved = computed(
  () =>
    !!selectedSeat.value &&
    !!reservation.value &&
    selectedSeat.value.toUpperCase() === reservation.value.seat.toUpperCase(),
);
const canBook = computed(() => !!selectedSeat.value && !reservation.value);
const canChange = computed(
  () => !!selectedSeat.value && !!reservation.value && !sameAsReserved.value,
);
const pendingLabel = computed(() => pending.value?.label ?? '');
const pendingIsCancel = computed(
  () => pending.value?.kind === 'action' && pending.value.actionKind === 'cancel',
);

const freeWidth = (row: { free: number; total: number }) =>
  `${row.total ? Math.round((row.free / row.total) * 100) : 0}%`;

function message(error: unknown): string {
  return error instanceof Error ? error.message : String(error);
}

function fail(reason: unknown, scope: string) {
  console.error('[campus] library booking', scope, reason);
  error.value = message(reason);
}

async function loadFloors(force = false) {
  loading.value = true;
  error.value = '';
  try {
    const fresh = (await bridge.schoolQuery(
      { type: 'libraryFloors' },
      'libraryFloors',
      force,
    )) as LibraryFloor[];
    floors.value = fresh;
    campus.value ||= fresh[0]?.campus ?? '';
    const next = fresh.find((item) => item.campus === campus.value)?.code ?? '';
    if (next && next !== floor.value) {
      floor.value = next;
      await loadAreas(force);
    } else if (!areas.value.length && floor.value) {
      await loadAreas(force);
    }
  } catch (e) {
    fail(e, 'floors');
  } finally {
    loading.value = false;
  }
}

async function loadAreas(force = false) {
  if (!floor.value) return;
  areas.value = [];
  area.value = '';
  seats.value = [];
  stats.value = [];
  selectedSeat.value = '';
  stage.value = 'idle';
  pending.value = null;
  loading.value = true;
  error.value = '';
  try {
    const result = await siteQuery<LibraryAreas>(
      { type: 'libraryAreas', floor: floor.value },
      'library',
      () => bridge.refreshLibrarySession(),
      cacheName('libraryAreas', { floor: floor.value }),
      force,
    );
    areas.value = result.areas;
    area.value = result.areas[0]?.code ?? '';
    if (area.value) await loadSeats(force);
  } catch (e) {
    fail(e, 'areas');
  } finally {
    loading.value = false;
  }
}

async function loadSeats(force = false) {
  if (!area.value) return;
  loading.value = true;
  error.value = '';
  try {
    const result = await siteQuery<LibrarySeats>(
      { type: 'librarySeats', area: area.value },
      'library',
      () => bridge.refreshLibrarySession(),
      cacheName('librarySeats', { area: area.value }),
      force,
    );
    seats.value = result.seats;
    stats.value = result.stats;
    if (
      selectedSeat.value &&
      !result.seats.some((seat) => seat.id === selectedSeat.value && seat.free)
    ) {
      selectedSeat.value = '';
      stage.value = 'idle';
      pending.value = null;
    }
  } catch (e) {
    fail(e, 'seats');
  } finally {
    loading.value = false;
  }
}

async function loadReservations(force = false) {
  resLoading.value = true;
  try {
    const data = await siteQuery<ReservationsPayload>(
      reservationsQuery,
      'library',
      () => bridge.refreshLibrarySession(),
      'libraryReservations',
      force,
    );
    reservation.value = data?.reservation ?? null;
  } catch (e) {
    fail(e, 'reservations');
  } finally {
    resLoading.value = false;
  }
}

function changeCampus(value: string) {
  campus.value = value;
  floor.value = floors.value.find((item) => item.campus === value)?.code ?? '';
  void loadAreas();
}

function changeFloor(value: string) {
  floor.value = value;
  void loadAreas();
}

function openArea(code: string) {
  if (area.value === code) return;
  area.value = code;
  selectedSeat.value = '';
  stage.value = 'idle';
  pending.value = null;
  void loadSeats();
}

function pickSeat(seat: LibrarySeat) {
  if (!seat.free) return;
  selectedSeat.value = seat.id;
  stage.value = 'idle';
  pending.value = null;
  notice.value = '';
  error.value = '';
}

function refreshAll() {
  void loadReservations(true);
  if (area.value) void loadSeats(true);
  else void loadAreas(true);
}

function callWrite(write: Pending, confirm: boolean): Promise<WriteResult> {
  if (write.kind === 'book') {
    return bookingBridge.libraryBook({
      seat: write.seat,
      area: area.value,
      confirm,
    }) as Promise<WriteResult>;
  }
  if (write.kind === 'change') {
    return bookingBridge.libraryChange({
      seat: write.seat,
      area: area.value,
      confirm,
    }) as Promise<WriteResult>;
  }
  return bookingBridge.libraryAction({
    kind: write.actionKind,
    reserveId: reservation.value?.reserveId ?? '',
    confirm,
  }) as Promise<WriteResult>;
}

async function startPreview(write: Pending) {
  if (write.kind === 'action' && !reservation.value?.reserveId) {
    error.value = '预约编号缺失，请刷新后重试';
    return;
  }
  busy.value = true;
  error.value = '';
  notice.value = '';
  try {
    await callWrite(write, false);
    pending.value = write;
    stage.value = 'confirm';
  } catch (e) {
    fail(e, 'preview');
  } finally {
    busy.value = false;
  }
}

function previewBook() {
  if (!selectedSeat.value) return;
  void startPreview({ kind: 'book', seat: selectedSeat.value, label: '预约' });
}

function previewChange() {
  if (!selectedSeat.value) return;
  void startPreview({ kind: 'change', seat: selectedSeat.value, label: '换座' });
}

function previewAction(action: ReservationAction) {
  void startPreview({ kind: 'action', actionKind: action.kind, label: action.label });
}

function cancelConfirm() {
  pending.value = null;
  stage.value = 'idle';
}

async function submit() {
  const write = pending.value;
  if (!write) return;
  busy.value = true;
  error.value = '';
  notice.value = '';
  try {
    const result = await callWrite(write, true);
    notice.value = result?.message || '操作已提交，已刷新最新状态。';
    pending.value = null;
    stage.value = 'idle';
    selectedSeat.value = '';
    await Promise.all([loadReservations(true), loadSeats(true)]);
  } catch (e) {
    // The result may be unknown; do not retry automatically.
    fail(e, 'submit');
    notice.value = '操作结果未自动重试，请刷新确认学校状态。';
    pending.value = null;
    stage.value = 'idle';
  } finally {
    busy.value = false;
  }
}

onMounted(() => {
  void loadFloors();
  void loadReservations();
});
</script>

<template>
  <CampusHeaderSlot slot="meta">
    <span v-if="subtitle">{{ subtitle }}</span>
  </CampusHeaderSlot>
  <CampusHeaderSlot slot="tools">
    <select
      class="cv-select"
      :value="campus"
      aria-label="校区"
      @change="changeCampus(($event.target as HTMLSelectElement).value)"
    >
      <option v-for="option in campusOptions" :key="option.value" :value="option.value">
        {{ option.label }}
      </option>
    </select>
    <select
      class="cv-select"
      :value="floor"
      aria-label="楼层"
      @change="changeFloor(($event.target as HTMLSelectElement).value)"
    >
      <option v-for="option in floorOptions" :key="option.value" :value="option.value">
        {{ option.label }}
      </option>
    </select>
    <button type="button" class="cv-btn" :disabled="loading || busy" @click="refreshAll">
      刷新
    </button>
  </CampusHeaderSlot>

  <InlineAlert v-if="error" tone="error" :title="error" />
  <InlineAlert v-if="notice" tone="info" :title="notice" />

  <div class="cv-cols lcr">
    <div class="cv-panel cv-list">
      <div class="cv-lh">{{ floorName || '阅览区域' }}<span>空余</span></div>
      <div v-if="loading && !areaRows.length" class="cv-placeholder">正在读取区域…</div>
      <div v-else-if="!areaRows.length" class="cv-placeholder">这一层没有可查询的区域</div>
      <template v-else>
        <button
          v-for="row in areaRows"
          :key="row.code"
          type="button"
          class="cv-item plain"
          :class="{ on: row.code === area }"
          @click="openArea(row.code)"
        >
          <b>{{ row.name }}</b>
          <span class="cv-n">{{ row.total ? `${row.free} / ${row.total}` : '—' }}</span>
          <span class="s cv-occ" aria-hidden="true"
            ><i :style="{ width: freeWidth(row) }"></i
          ></span>
        </button>
      </template>
    </div>

    <div class="cv-center">
      <div class="cv-ch">
        <b>{{ areaName || floorName || '座位图' }}</b>
        <span v-if="current" class="meta">空余 {{ current.free }} / {{ current.total }}</span>
      </div>
      <div v-if="!area" class="cv-placeholder">选择一个区域查看座位分布。</div>
      <div v-else-if="loading && !seats.length" class="cv-empty">
        <CalendarClock :size="22" /><b>正在读取座位…</b>
      </div>
      <div v-else-if="seats.length" class="cv-panel cv-scroll library-map">
        <SeatMap
          :seats="seats"
          :selected="selectedSeat"
          selectable
          label="图书馆座位图"
          @select="pickSeat"
        />
        <p v-if="sameAsReserved" class="seat-note">这个座位就是当前的预约。</p>
        <p v-else-if="selectedSeat" class="seat-note">
          已选 {{ selectedSeat }}，在右侧确认预约或换座。
        </p>
      </div>
      <div v-else class="cv-placeholder">暂时无法读取这个区域的座位。</div>
    </div>

    <div class="cv-panel cv-detail">
      <div class="cv-ch">
        <b>我的预约</b>
        <span class="end">
          <button
            type="button"
            class="cv-btn sm"
            :disabled="busy || resLoading"
            @click="loadReservations(true)"
          >
            刷新
          </button>
        </span>
      </div>

      <div v-if="resLoading && !reservation" class="cv-empty compact">
        <CalendarClock :size="20" /><b>正在读取预约…</b>
      </div>
      <div v-else-if="!reservation" class="cv-empty compact">
        <CalendarClock :size="20" />
        <b>当前没有图书馆预约</b>
        <span>在中间选择空座位后点预约。</span>
      </div>
      <template v-else>
        <div class="res-card">
          <div class="l1">
            <b>{{ reservation.area }} · {{ reservation.seat }}</b>
            <span class="cv-badge accent">{{ reservation.status || '已预约' }}</span>
          </div>
          <small class="cv-muted">预约号 {{ reservation.reserveId || '—' }}</small>
        </div>
        <div v-if="reservation.actions.length && stage === 'idle'" class="res-actions">
          <button
            v-for="action in reservation.actions"
            :key="action.kind"
            type="button"
            class="cv-btn sm"
            :class="{ danger: action.kind === 'cancel' }"
            :disabled="busy"
            @click="previewAction(action)"
          >
            <DoorOpen v-if="action.kind === 'checkin'" :size="13" />
            {{ action.label }}
          </button>
        </div>
        <p v-else-if="!reservation.actions.length" class="cv-nodata">
          学校页面没有给出可执行的操作。
        </p>
      </template>

      <div v-if="selectedSeat" class="cv-blk">
        <h4>
          所选座位<span>{{ selectedSeat }}</span>
        </h4>
        <p v-if="sameAsReserved" class="cv-muted">这已经是你的座位，无需操作。</p>
        <p v-else class="cv-muted">{{ areaName || '当前区域' }} · {{ selectedSeat }}</p>
        <div v-if="stage === 'idle' && (canBook || canChange)" class="booking-actions">
          <button
            v-if="canBook"
            type="button"
            class="cv-btn primary"
            :disabled="busy"
            @click="previewBook"
          >
            预约
          </button>
          <button
            v-if="canChange"
            type="button"
            class="cv-btn primary"
            :disabled="busy"
            @click="previewChange"
          >
            换座
          </button>
        </div>
      </div>

      <template v-if="stage === 'confirm'">
        <InlineAlert tone="warning" :title="`再点一次「确认${pendingLabel}」才会提交`" />
        <div class="booking-actions">
          <button type="button" class="cv-btn primary" :disabled="busy" @click="submit">
            确认{{ pendingLabel }}
          </button>
          <button type="button" class="cv-btn" :disabled="busy" @click="cancelConfirm">取消</button>
        </div>
        <p v-if="pendingIsCancel" class="cv-nodata">取消预约后不可撤回。</p>
      </template>
    </div>
  </div>
</template>

<style scoped>
.library-map {
  padding: 14px 16px;
}
.cv-occ {
  height: 3px;
  margin-top: 3px;
  border-radius: 2px;
  background: var(--surface-sunken);
  overflow: hidden;
}
.cv-occ i {
  display: block;
  height: 100%;
  border-radius: 2px;
  background: var(--success);
}
.seat-note {
  margin: 0;
  color: var(--text-tertiary);
  font-size: 12px;
}
.res-card {
  display: flex;
  flex-direction: column;
  gap: 2px;
  padding: 8px 0;
  border-bottom: 1px solid var(--divider);
}
.res-card .l1 {
  display: flex;
  align-items: center;
  gap: 6px;
}
.res-card .l1 b {
  overflow: hidden;
  font-weight: 500;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.res-card .l1 .cv-badge {
  margin-left: auto;
}
.res-actions {
  display: flex;
  flex-wrap: wrap;
  gap: 8px;
  padding-top: 2px;
}
.booking-actions {
  display: flex;
  gap: 8px;
  margin-top: 4px;
}
</style>
