<script setup lang="ts">
import { computed, onMounted, ref } from 'vue';
import { Footprints } from 'lucide-vue-next';
import CampusHeaderSlot from '../../widgets/CampusHeaderSlot.vue';
import InlineAlert from '../../../../components/ui/InlineAlert.vue';
import { bridge } from '../../../../shared/bridge';
import { siteQuery } from '../../campusSession';
import type {
  RunDetail,
  RunRecord,
  RunSummary,
  RunTermOption,
  SchoolQuery,
} from '../../../../types';

/**
 * 乐跑 (layout v2): terms on the left, the term summary and per-run records in
 * the centre. The personal endpoints live under the legacy PHP path; the v3
 * reports are school-wide aggregates and are not shown here.
 */
const terms = ref<RunTermOption[]>([]);
const term = ref('');
const summary = ref<RunSummary | null>(null);
const detail = ref<RunDetail | null>(null);
const loading = ref(false);
const error = ref('');

const fitnessQuery = <T,>(query: SchoolQuery, cache?: string) =>
  siteQuery<T>(query, 'fitness', () => bridge.refreshFitnessSession(), cache);

const termName = computed(
  () => terms.value.find((item) => String(item.id) === term.value)?.name ?? '',
);
const records = computed<RunRecord[]>(() => detail.value?.record_list ?? []);
const stats = computed(() => {
  const value = summary.value;
  if (!value) return [];
  return [
    { label: '有效次数', value: `${value.total_score_num || 0} 次` },
    { label: '有效里程', value: `${value.total_score_distance || 0} km` },
    { label: '晨跑', value: `${value.morning_run_num || 0} 次` },
    { label: '有效时长', value: value.total_score_time || '0' },
    { label: '分数', value: value.score && value.score !== '--' ? `${value.score} 分` : '暂无' },
  ];
});

async function loadTerms() {
  loading.value = true;
  error.value = '';
  try {
    terms.value = await fitnessQuery<RunTermOption[]>({ type: 'runTerms' }, 'runTerms');
    if (!terms.value.length) {
      error.value = '没有找到乐跑学期';
      return;
    }
    term.value ||= String(terms.value[0].id);
    await loadTerm();
  } catch (e) {
    error.value = e instanceof Error ? e.message : String(e);
  } finally {
    loading.value = false;
  }
}

async function loadTerm() {
  if (!term.value) return;
  loading.value = true;
  error.value = '';
  try {
    const [value, records] = await Promise.all([
      fitnessQuery<RunSummary>({ type: 'runTerm', term: term.value }, `runTerm:${term.value}`),
      fitnessQuery<RunDetail>({ type: 'runDetail', term: term.value }, `runDetail:${term.value}`),
    ]);
    summary.value = value;
    detail.value = records;
  } catch (e) {
    error.value = e instanceof Error ? e.message : String(e);
  } finally {
    loading.value = false;
  }
}

function changeTerm(value: string) {
  if (term.value === value) return;
  term.value = value;
  summary.value = null;
  detail.value = null;
  void loadTerm();
}

onMounted(() => void loadTerms());
</script>

<template>
  <CampusHeaderSlot slot="meta">
    <span>{{ termName }}</span>
  </CampusHeaderSlot>
  <CampusHeaderSlot slot="tools">
    <button type="button" class="cv-btn" :disabled="loading" @click="loadTerms">刷新</button>
  </CampusHeaderSlot>

  <div class="cv-cols lc">
    <div class="cv-panel cv-list">
      <div class="cv-lh"><span>学期</span></div>
      <button
        v-for="item in terms"
        :key="item.id"
        type="button"
        class="cv-item plain"
        :class="{ on: term === String(item.id) }"
        @click="changeTerm(String(item.id))"
      >
        <b>{{ item.name }}</b>
      </button>
      <div v-if="!terms.length && !loading" class="cv-empty compact">
        <Footprints :size="18" /><b>暂无乐跑学期</b>
      </div>
    </div>

    <div class="cv-center">
      <InlineAlert v-if="error" tone="error" :title="error" />
      <div class="cv-ch">
        <b>{{ termName || '乐跑' }}</b>
        <span class="meta">个人有效记录</span>
      </div>

      <div v-if="loading && !summary" class="cv-empty">
        <Footprints :size="22" /><b>正在读取乐跑数据…</b>
      </div>
      <template v-else>
        <div class="run-stats">
          <div v-for="item in stats" :key="item.label" class="run-stat">
            <span class="label">{{ item.label }}</span>
            <span class="value">{{ item.value }}</span>
          </div>
        </div>

        <div v-if="detail" class="cv-panel run-table">
          <div class="cv-thead" style="--cols: minmax(150px, 1fr) 90px 90px 80px 70px">
            <span>开始时间</span><span>里程</span><span>时长</span><span>配速</span
            ><span>步数</span>
          </div>
          <div v-if="!records.length" class="cv-empty compact">
            <Footprints :size="20" /><b>这个学期还没有单次记录</b>
          </div>
          <div
            v-for="(record, index) in records"
            :key="`${record.start_time}-${index}`"
            class="cv-tr"
            style="--cols: minmax(150px, 1fr) 90px 90px 80px 70px"
          >
            <span class="cv-ellip">{{ record.start_time }}</span>
            <span class="cv-num">{{ record.original_distance }} km</span>
            <span class="cv-num">{{ record.used_time }}</span>
            <span class="cv-num">{{ record.rate }}</span>
            <span class="cv-num">{{ record.step_num }}</span>
          </div>
        </div>
      </template>
    </div>
  </div>
</template>

<style scoped>
.run-stats {
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(110px, 1fr));
  gap: 8px;
}
.run-stat {
  display: flex;
  flex-direction: column;
  gap: 3px;
  padding: 10px 12px;
  border: 1px solid var(--border);
  border-radius: var(--radius);
  background: var(--surface);
}
.run-stat .label {
  color: var(--text-tertiary);
  font-size: 11.5px;
}
.run-stat .value {
  font-size: 15px;
  font-weight: 600;
  font-variant-numeric: tabular-nums;
}
.run-table .cv-tr {
  height: 38px;
}
</style>
