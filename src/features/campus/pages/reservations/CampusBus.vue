<script setup lang="ts">
import { computed, onMounted, ref } from 'vue';
import { Bus } from 'lucide-vue-next';
import CampusHeaderSlot from '../../widgets/CampusHeaderSlot.vue';
import InlineAlert from '../../../../components/ui/InlineAlert.vue';
import { bridge } from '../../../../shared/bridge';
import type { BusDay } from '../../../../types';

/**
 * 校车 (layout v2): one day's runs with remaining seats. The line endpoint is
 * public; reservation is not exposed here yet.
 */
function today(): string {
  const now = new Date();
  const pad = (value: number) => String(value).padStart(2, '0');
  return `${now.getFullYear()}-${pad(now.getMonth() + 1)}-${pad(now.getDate())}`;
}

const date = ref(today());
const day = ref<BusDay | null>(null);
const loading = ref(false);
const error = ref('');

const rows = computed(() =>
  [...(day.value?.rows ?? [])].sort((left, right) => left.time.localeCompare(right.time)),
);
const summary = computed(() => {
  if (!day.value) return '';
  const total = rows.value.reduce((sum, run) => sum + Math.max(0, run.seats - run.used), 0);
  return `${rows.value.length} 班 · 余 ${total} 座`;
});

async function load(force = false) {
  loading.value = true;
  error.value = '';
  try {
    day.value = (await bridge.schoolQuery(
      { type: 'bus', date: date.value },
      `bus:${date.value}`,
      force,
    )) as BusDay;
  } catch (e) {
    console.error('[campus] bus', e);
    error.value = e instanceof Error ? e.message : String(e);
  } finally {
    loading.value = false;
  }
}

function changeDate(value: string) {
  date.value = value;
  if (value) void load();
}

onMounted(() => void load());
</script>

<template>
  <CampusHeaderSlot slot="meta">
    <span>{{ summary }}</span>
  </CampusHeaderSlot>
  <CampusHeaderSlot slot="tools">
    <input
      class="cv-select"
      type="date"
      :value="date"
      aria-label="选择乘车日期"
      @change="changeDate(($event.target as HTMLInputElement).value)"
    />
    <button type="button" class="cv-btn" :disabled="loading" @click="load(true)">刷新</button>
  </CampusHeaderSlot>

  <div class="cv-cols" style="grid-template-columns: minmax(0, 1fr)">
    <div class="cv-center">
      <InlineAlert v-if="error" tone="error" :title="error" />
      <div v-if="loading && !day" class="cv-empty"><Bus :size="22" /><b>正在读取校车线路…</b></div>
      <div v-else-if="!rows.length" class="cv-empty">
        <Bus :size="22" />
        <b>{{ date }} 没有班车</b>
        <span>周末和假期通常只保留少量班次，换一天看看。</span>
      </div>
      <div v-else class="cv-panel">
        <div
          class="cv-thead bus-head"
          style="--cols: 64px minmax(180px, 1.4fr) minmax(140px, 1fr) 70px 110px"
        >
          <span>时间</span><span>线路</span><span>从 → 到</span><span>余座</span><span>类型</span>
        </div>
        <div
          v-for="(run, index) in rows"
          :key="`${run.line}-${run.time}-${index}`"
          class="cv-tr bus-row"
          style="--cols: 64px minmax(180px, 1.4fr) minmax(140px, 1fr) 70px 110px"
        >
          <span class="cv-num">{{ run.time.slice(0, 5) }}</span>
          <span class="cv-ellip">{{ run.line }}</span>
          <span class="cv-muted cv-ellip">{{ run.from }} → {{ run.to }}</span>
          <span class="cv-num" :class="{ tight: run.seats - run.used <= 3 }">
            {{ Math.max(0, run.seats - run.used) }} / {{ run.seats }}
          </span>
          <span class="cv-muted cv-ellip">{{ run.label || '普通' }}</span>
        </div>
      </div>
    </div>
  </div>
</template>

<style scoped>
.bus-row {
  height: 40px;
}
.tight {
  color: var(--warning, var(--danger));
}
</style>
