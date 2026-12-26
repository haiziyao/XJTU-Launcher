<script setup lang="ts">
import { computed, onMounted, ref } from 'vue';
import { CalendarCheck, MapPin } from 'lucide-vue-next';
import CampusHeaderSlot from '../../widgets/CampusHeaderSlot.vue';
import InlineAlert from '../../../../components/ui/InlineAlert.vue';
import { bridge } from '../../../../shared/bridge';
import { siteQuery } from '../../campusSession';
import type {
  FitnessBookingSlot,
  FitnessDateList,
  FitnessPlan,
  SchoolQuery,
} from '../../../../types';

/**
 * 体测预约 (layout v2): plan and locations on the left, dates and bookable
 * classes in the centre, the picked class and the two-step confirmation on the
 * right. Booking is a write: the first click only previews, the second one
 * submits. Results are never retried automatically.
 */
const plan = ref<FitnessPlan | null>(null);
const location = ref<number | null>(null);
const dates = ref<string[]>([]);
const date = ref('');
const slots = ref<FitnessBookingSlot[]>([]);
const selected = ref<FitnessBookingSlot | null>(null);
const stage = ref<'idle' | 'confirm'>('idle');
const loading = ref(false);
const busy = ref(false);
const error = ref('');
const notice = ref('');

const fitnessQuery = <T,>(query: SchoolQuery, cache?: string) =>
  siteQuery<T>(query, 'fitness', () => bridge.refreshFitnessSession(), cache);

const locationName = computed(
  () =>
    plan.value?.plan_class.find((item) => item.location_id === location.value)?.plan_class_name ??
    '',
);
const available = computed(() => slots.value.filter((slot) => slot.status === 1));
const remaining = (slot: FitnessBookingSlot) => Math.max(0, slot.maxnum - slot.appoint_num);

async function loadPlan() {
  loading.value = true;
  error.value = '';
  try {
    plan.value = await fitnessQuery<FitnessPlan>({ type: 'fitnessPlan' }, 'fitnessPlan');
    if (!plan.value?.plan_class.length) {
      error.value = '当前没有开放的体测计划';
      return;
    }
    location.value ??= plan.value.plan_class[0].location_id;
    await loadDates();
  } catch (e) {
    error.value = e instanceof Error ? e.message : String(e);
  } finally {
    loading.value = false;
  }
}

async function loadDates() {
  if (!plan.value || location.value == null) return;
  dates.value = [];
  date.value = '';
  slots.value = [];
  selected.value = null;
  const rows = await fitnessQuery<FitnessDateList[]>({
    type: 'fitnessSlots',
    date: '2099-01-01',
    plan: String(plan.value.plan_id),
    location: String(location.value),
  });
  dates.value = rows.flatMap((row) => row.appoint_date ?? []);
  if (dates.value.length) {
    date.value = dates.value[0];
    await loadSlots();
  }
}

async function loadSlots() {
  if (!plan.value || location.value == null || !date.value) return;
  loading.value = true;
  error.value = '';
  try {
    slots.value = await fitnessQuery<FitnessBookingSlot[]>({
      type: 'fitnessSlots',
      date: date.value,
      plan: String(plan.value.plan_id),
      location: String(location.value),
    });
    selected.value = null;
    stage.value = 'idle';
  } catch (e) {
    error.value = e instanceof Error ? e.message : String(e);
  } finally {
    loading.value = false;
  }
}

function pickLocation(id: number) {
  if (location.value === id) return;
  location.value = id;
  void loadDates().catch((e) => (error.value = e instanceof Error ? e.message : String(e)));
}

function pickDate(value: string) {
  if (date.value === value) return;
  date.value = value;
  void loadSlots();
}

function pickSlot(slot: FitnessBookingSlot) {
  selected.value = slot;
  stage.value = 'idle';
  notice.value = '';
}

async function preview() {
  const slot = selected.value;
  if (!slot) return;
  stage.value = 'idle';
  busy.value = true;
  error.value = '';
  try {
    await bridge.fitnessAppoint({
      classId: String(slot.class_id),
      classTime: slot.class_time,
      locationId: String(location.value ?? ''),
      confirm: false,
    });
    stage.value = 'confirm';
  } catch (e) {
    error.value = e instanceof Error ? e.message : String(e);
  } finally {
    busy.value = false;
  }
}

async function submit() {
  const slot = selected.value;
  if (!slot) return;
  busy.value = true;
  error.value = '';
  try {
    await bridge.fitnessAppoint({
      classId: String(slot.class_id),
      classTime: slot.class_time,
      locationId: String(location.value ?? ''),
      confirm: true,
    });
    stage.value = 'idle';
    selected.value = null;
    notice.value = '已提交预约，请刷新后确认学校状态。';
    await loadSlots();
  } catch (e) {
    // The result may be unknown; do not retry automatically.
    error.value = e instanceof Error ? e.message : String(e);
    stage.value = 'idle';
  } finally {
    busy.value = false;
  }
}

onMounted(() => void loadPlan());
</script>

<template>
  <CampusHeaderSlot slot="meta">
    <span v-if="plan">{{ plan.plan_name }}</span>
  </CampusHeaderSlot>
  <CampusHeaderSlot slot="tools">
    <button type="button" class="cv-btn" :disabled="loading" @click="loadPlan">刷新</button>
  </CampusHeaderSlot>

  <div class="cv-cols lcr">
    <div class="cv-panel cv-list">
      <div class="cv-lh"><span>场地</span></div>
      <button
        v-for="item in plan?.plan_class ?? []"
        :key="item.location_id"
        type="button"
        class="cv-item plain"
        :class="{ on: location === item.location_id }"
        @click="pickLocation(item.location_id)"
      >
        <b>{{ item.plan_class_name }}</b>
      </button>
      <div class="cv-lh"><span>可约日期</span></div>
      <button
        v-for="day in dates"
        :key="day"
        type="button"
        class="cv-item plain"
        :class="{ on: date === day }"
        @click="pickDate(day)"
      >
        <b>{{ day }}</b>
      </button>
      <div v-if="!dates.length && !loading" class="cv-empty compact">
        <CalendarCheck :size="18" /><b>暂无可约日期</b>
      </div>
    </div>

    <div class="cv-center">
      <InlineAlert v-if="error" tone="error" :title="error" />
      <InlineAlert v-if="notice" tone="info" :title="notice" />
      <div class="cv-ch">
        <b>{{ locationName || '体测预约' }}</b>
        <span class="meta">{{ date || '选择日期' }} · {{ available.length }} 个可约场次</span>
      </div>
      <div v-if="loading && !slots.length" class="cv-empty">
        <CalendarCheck :size="22" /><b>正在读取可约场次…</b>
      </div>
      <div v-else-if="!slots.length" class="cv-empty">
        <CalendarCheck :size="22" /><b>这一天没有可预约场次</b>
      </div>
      <div v-else class="cv-panel cv-tbl">
        <div class="cv-thead" style="--cols: minmax(120px, 1fr) 110px 90px 80px">
          <span>时间</span><span>批次</span><span>余量</span><span>状态</span>
        </div>
        <button
          v-for="slot in slots"
          :key="`${slot.class_id}-${slot.test_time}`"
          type="button"
          class="cv-tr booking-row"
          :class="{ on: selected?.class_id === slot.class_id }"
          style="--cols: minmax(120px, 1fr) 110px 90px 80px"
          :disabled="slot.status !== 1"
          @click="pickSlot(slot)"
        >
          <span class="cv-num">{{ slot.test_time }}</span>
          <span class="cv-ellip">{{ slot.class_name }}</span>
          <span class="cv-num">{{ remaining(slot) }} / {{ slot.maxnum }}</span>
          <span class="cv-muted">{{ slot.status === 1 ? '可约' : '已满' }}</span>
        </button>
      </div>
    </div>

    <div class="cv-panel cv-detail">
      <div class="cv-ch"><b>预约</b></div>
      <div v-if="!selected" class="cv-placeholder">
        <MapPin :size="18" />
        选择左侧场次查看详情。
      </div>
      <template v-else>
        <p class="pick-time">{{ selected.test_time }}</p>
        <p class="pick-meta">
          {{ locationName }} · {{ selected.class_name }} · {{ selected.class_time }}
        </p>
        <p class="pick-meta">余量 {{ remaining(selected) }} / {{ selected.maxnum }}</p>
        <InlineAlert
          v-if="plan && plan.black_status !== -1"
          tone="warning"
          title="账号可能受预约限制，请以学校提示为准"
        />
        <InlineAlert
          v-if="stage === 'confirm'"
          tone="warning"
          title="再点一次「确认提交」才会真正预约"
        />
        <div class="booking-actions">
          <button
            v-if="stage === 'idle'"
            type="button"
            class="cv-btn primary"
            :disabled="busy"
            @click="preview"
          >
            预约
          </button>
          <button v-else type="button" class="cv-btn primary" :disabled="busy" @click="submit">
            确认提交
          </button>
          <button
            v-if="stage === 'confirm'"
            type="button"
            class="cv-btn"
            :disabled="busy"
            @click="stage = 'idle'"
          >
            取消
          </button>
        </div>
      </template>
    </div>
  </div>
</template>

<style scoped>
.booking-row {
  width: 100%;
  height: 40px;
  border: 0;
  background: transparent;
  color: inherit;
  text-align: left;
  cursor: pointer;
}
.booking-row:hover:not(:disabled) {
  background: var(--surface-hover);
}
.booking-row.on {
  background: var(--accent-soft, var(--surface-subtle));
}
.booking-row:disabled {
  color: var(--text-tertiary);
  cursor: default;
}
.pick-time {
  margin: 0;
  font-size: 18px;
  font-weight: 600;
}
.pick-meta {
  margin: 0;
  color: var(--text-secondary);
  font-size: 12.5px;
}
.booking-actions {
  display: flex;
  gap: 8px;
  margin-top: 4px;
}
</style>
