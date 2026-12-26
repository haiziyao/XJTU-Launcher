<script setup lang="ts">
import { computed, onMounted, ref, watch } from 'vue';
import { GraduationCap } from 'lucide-vue-next';
import CampusHeaderSlot from '../../widgets/CampusHeaderSlot.vue';
import InlineAlert from '../../../../components/ui/InlineAlert.vue';
import { bridge } from '../../../../shared/bridge';
import { siteQuery } from '../../campusSession';
import { applyCached, cacheName } from '../../../../shared/cache';
import { updatedInfo } from '../../../../shared/domain';
import type { SchoolQuery } from '../../../../types';
import type {
  SportsCourseHomework,
  SportsCourseHomeworkItem,
  SportsCourseRow,
  SportsCourseScoreItem,
} from '../../../../types/sportsCourse';

/**
 * 体育课成绩: the term's course-score rows on the left, the selected course's
 * score items and homework on the right. Both queries already exist in the Rust
 * `Query` enum and are served by the fitness site's own session. The score
 * endpoint publishes nothing for a term without a score (`data: []`); that is
 * shown as "本学期没有体育课成绩" rather than filled with placeholder rows.
 *
 * The TypeScript `SchoolQuery` union has not listed these two variants yet, so
 * the cast below is the only place the page steps outside it. The object is
 * serialized as-is and the Rust side validates `course`.
 */
type SportsCourseQuery =
  { type: 'sportsCourse' } | { type: 'sportsCourseHomework'; course: string };

const sportsQuery = <T,>(query: SportsCourseQuery, cache?: string, force = false) =>
  siteQuery<T>(
    query as unknown as SchoolQuery,
    'fitness',
    () => bridge.refreshFitnessSession(),
    cache,
    force,
  );

const courses = ref<SportsCourseRow[]>([]);
const selectedIndex = ref(0);
const homework = ref<SportsCourseHomeworkItem[]>([]);
const loading = ref(false);
const homeworkLoading = ref(false);
const homeworkNote = ref('');
const homeworkError = ref('');
const error = ref('');
const loadedAt = ref<number | null>(null);
// A course change while homework is still loading must not let the old reply
// land on the new course.
let homeworkGeneration = 0;

const selected = computed<SportsCourseRow | null>(() => courses.value[selectedIndex.value] ?? null);
const selectedName = computed(() =>
  selected.value ? courseName(selected.value, selectedIndex.value) : '',
);
const selectedScore = computed(() => courseScore(selected.value));
const selectedGrade = computed(() => text(selected.value?.grade));
const selectedId = computed(() => courseId(selected.value));
const scoreItems = computed(() => scoreItemsOf(selected.value));

function isRecord(value: unknown): value is Record<string, unknown> {
  return !!value && typeof value === 'object' && !Array.isArray(value);
}

function text(value: unknown): string {
  if (value == null) return '';
  if (typeof value === 'string') return value.trim();
  if (typeof value === 'number') return String(value);
  return '';
}

function courseName(row: SportsCourseRow, index: number): string {
  return text(row.name) || text(row.course_name) || text(row.courseName) || `课程 ${index + 1}`;
}

function courseScore(row: SportsCourseRow | null): string {
  if (!row) return '';
  return text(row.total_score) || text(row.score) || text(row.grade);
}

/** The id the homework query needs; the platform names it `course_id`. */
function courseId(row: SportsCourseRow | null): string {
  if (!row) return '';
  const id = text(row.course_id) || text(row.courseId) || text(row.courseid) || text(row.id);
  return id.length <= 64 ? id : '';
}

function scoreItemsOf(row: SportsCourseRow | null): SportsCourseScoreItem[] {
  const list = row?.score_list;
  return Array.isArray(list) ? (list.filter(isRecord) as SportsCourseScoreItem[]) : [];
}

/**
 * `getStudentGymScore` answers `data: []` when the term has no published score.
 * A published score is an object (`total_score`); the platform keeps its item
 * detail in a sibling `detail` list that the adapter does not return yet, so
 * accept the object instead of reporting an empty term when there is a score.
 */
function normalizeCourses(value: unknown): SportsCourseRow[] {
  if (Array.isArray(value)) {
    return value.filter(isRecord) as SportsCourseRow[];
  }
  if (isRecord(value) && (value.total_score != null || value.score_list != null)) {
    return [{ ...value, name: '体育课成绩' } as SportsCourseRow];
  }
  return [];
}

function normalizeHomework(value: unknown): SportsCourseHomeworkItem[] {
  if (!isRecord(value)) return [];
  const list = (value as SportsCourseHomework).homework_list;
  return Array.isArray(list) ? (list.filter(isRecord) as SportsCourseHomeworkItem[]) : [];
}

function pair(first: unknown, second: unknown): string {
  return [text(first), text(second)].filter(Boolean).join(' / ');
}

function weightText(item: SportsCourseScoreItem): string {
  const weight = text(item.weight);
  return weight ? `${weight}%` : '';
}

function setCourses(value: unknown) {
  const previousId = courseId(selected.value);
  courses.value = normalizeCourses(value);
  const next = previousId ? courses.value.findIndex((row) => courseId(row) === previousId) : -1;
  selectedIndex.value = next >= 0 ? next : 0;
}

async function loadHomework(force = false) {
  const generation = ++homeworkGeneration;
  const row = selected.value;
  const id = courseId(row);
  homework.value = [];
  homeworkError.value = '';
  homeworkNote.value = '';
  homeworkLoading.value = false;
  if (!row) return;
  if (!id) {
    homeworkNote.value = '平台没有返回课程编号，无法查看这门课的作业。';
    return;
  }
  const params = { course: id };
  homeworkLoading.value = true;
  try {
    await applyCached<unknown>('sportsCourseHomework', params, (value) => {
      if (generation === homeworkGeneration) homework.value = normalizeHomework(value);
    });
    const value = await sportsQuery<unknown>(
      { type: 'sportsCourseHomework', course: id },
      cacheName('sportsCourseHomework', params),
      force,
    );
    if (generation === homeworkGeneration) homework.value = normalizeHomework(value);
  } catch (e) {
    console.error('[campus] sports course homework', id, e);
    if (generation === homeworkGeneration) {
      homeworkError.value = e instanceof Error ? e.message : String(e);
    }
  } finally {
    if (generation === homeworkGeneration) homeworkLoading.value = false;
  }
}

async function load(force = false) {
  loading.value = true;
  error.value = '';
  try {
    await applyCached<unknown>('sportsCourse', undefined, (value) => setCourses(value));
    const value = await sportsQuery<unknown>({ type: 'sportsCourse' }, 'sportsCourse', force);
    setCourses(value);
    loadedAt.value = Date.now();
  } catch (e) {
    console.error('[campus] sports course', e);
    error.value = e instanceof Error ? e.message : String(e);
  } finally {
    loading.value = false;
  }
}

async function refresh() {
  await load(true);
  await loadHomework(true);
}

function selectCourse(index: number) {
  if (selectedIndex.value === index) return;
  selectedIndex.value = index;
}

watch(selected, () => void loadHomework());
onMounted(() => void load());
</script>

<template>
  <CampusHeaderSlot slot="meta">
    <span v-if="loadedAt">更新于 {{ updatedInfo(loadedAt) }}</span>
  </CampusHeaderSlot>
  <CampusHeaderSlot slot="tools">
    <button type="button" class="cv-btn" :disabled="loading" @click="refresh">刷新</button>
  </CampusHeaderSlot>

  <InlineAlert v-if="error" tone="error" :title="error" />

  <div class="cv-cols lc">
    <div class="cv-panel cv-list">
      <div class="cv-lh">
        体育课<span>{{ courses.length || '' }}</span>
      </div>
      <div v-if="loading && !courses.length" class="cv-placeholder">正在读取体育课成绩…</div>
      <div v-else-if="error && !courses.length" class="cv-placeholder">体育课成绩没有读取成功</div>
      <div v-else-if="!courses.length" class="cv-empty compact">
        <GraduationCap :size="18" /><b>本学期没有体育课成绩</b>
      </div>
      <button
        v-for="(item, index) in courses"
        :key="`${courseId(item)}-${index}`"
        type="button"
        class="cv-item plain"
        :class="{ on: selectedIndex === index }"
        @click="selectCourse(index)"
      >
        <b>{{ courseName(item, index) }}</b>
        <span v-if="courseScore(item)" class="cv-n">{{ courseScore(item) }}</span>
      </button>
    </div>

    <div class="cv-center">
      <div class="cv-ch">
        <b>{{ selectedName || '体育课成绩' }}</b>
        <span class="meta">
          {{ selectedScore ? `总分 ${selectedScore}` : '来自体育平台' }}
        </span>
      </div>

      <div v-if="loading && !courses.length" class="cv-empty">
        <GraduationCap :size="22" /><b>正在读取体育课成绩…</b>
      </div>
      <div v-else-if="!courses.length" class="cv-empty">
        <GraduationCap :size="22" />
        <b>{{ error ? '体育课成绩没有读取成功' : '本学期没有体育课成绩' }}</b>
        <span v-if="!error">体育平台没有返回可显示的体育课成绩。</span>
      </div>
      <template v-else>
        <div v-if="selected" class="cv-panel sc-summary">
          <span class="sc-k">总分</span>
          <span class="sc-v">{{ selectedScore || '—' }}</span>
          <span class="sc-s">{{ selectedGrade || '成绩以学校平台为准' }}</span>
        </div>
        <div v-if="selected && !scoreItems.length" class="cv-note">
          平台没有返回这门课的分项成绩。
        </div>

        <div v-if="scoreItems.length" class="cv-panel sc-items">
          <div class="cv-thead" style="--cols: minmax(110px, 1fr) 110px 70px 70px">
            <span>分项</span><span>成绩</span><span>权重</span><span>得分</span>
          </div>
          <div
            v-for="(item, index) in scoreItems"
            :key="`${item.name}-${index}`"
            class="cv-tr"
            style="--cols: minmax(110px, 1fr) 110px 70px 70px"
          >
            <span class="cv-ellip">{{ item.name || '—' }}</span>
            <span class="cv-num">{{ pair(item.origin, item.original_score) || '—' }}</span>
            <span class="cv-num">{{ weightText(item) || '—' }}</span>
            <span class="cv-num">{{ text(item.score) || '—' }}</span>
          </div>
        </div>

        <div class="cv-panel sc-homework">
          <h4>
            课程作业<span>{{ homework.length }}</span>
          </h4>
          <div v-if="homeworkLoading && !homework.length" class="cv-placeholder">正在读取作业…</div>
          <div v-else-if="homeworkError && !homework.length" class="cv-note err">
            {{ homeworkError }}
          </div>
          <div v-else-if="homeworkNote" class="cv-note">{{ homeworkNote }}</div>
          <div v-else-if="!homework.length" class="cv-placeholder">
            {{ selectedId ? '这门体育课没有作业' : '平台没有返回课程编号，无法查看作业' }}
          </div>
          <div v-if="homeworkError && homework.length" class="cv-note err">
            {{ homeworkError }}
          </div>
          <div
            v-for="(item, index) in homework"
            :key="String(item.homework_id ?? index)"
            class="sc-hw"
          >
            <div class="l1">
              <b>{{ item.name || '未命名作业' }}</b>
              <span v-if="Number(item.is_school) === 1" class="cv-badge accent">学校作业</span>
              <span v-if="Number(item.time_status) === 1" class="cv-badge ok">进行中</span>
              <span v-else-if="Number(item.time_status) === 2" class="cv-badge muted">已结束</span>
            </div>
            <span class="cv-muted">
              {{ item.end_time ? `截止时间 ${item.end_time}` : '平台没有返回截止时间' }}
            </span>
          </div>
        </div>

        <div class="sc-note">成绩来自体育平台，应用内只读。</div>
      </template>
    </div>
  </div>
</template>

<style scoped>
.sc-summary {
  display: flex;
  align-items: baseline;
  gap: 10px;
  padding: 14px 16px;
}
.sc-summary .sc-k {
  color: var(--text-tertiary);
  font-size: 12px;
}
.sc-summary .sc-v {
  color: var(--text);
  font-size: 30px;
  font-weight: 600;
  font-variant-numeric: tabular-nums;
  line-height: 1.1;
}
.sc-summary .sc-s {
  color: var(--text-secondary);
  font-size: 12px;
}
.sc-items {
  overflow: hidden;
}
.sc-homework {
  padding: 10px 12px;
}
.sc-homework h4 {
  display: flex;
  align-items: baseline;
  gap: 6px;
  margin: 0 0 8px;
}
.sc-hw {
  display: flex;
  flex-direction: column;
  gap: 3px;
  padding: 8px 0;
  border-bottom: 1px solid var(--divider);
}
.sc-hw:last-child {
  border-bottom: 0;
}
.sc-hw .l1 {
  display: flex;
  align-items: center;
  gap: 6px;
  min-width: 0;
}
.sc-hw .l1 b {
  min-width: 0;
  overflow: hidden;
  font-size: 13px;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.sc-note {
  color: var(--text-tertiary);
  font-size: 11px;
}
.cv-note {
  color: var(--text-tertiary);
  font-size: 11.5px;
  line-height: 1.6;
}
.cv-note.err {
  color: var(--danger);
}
</style>
