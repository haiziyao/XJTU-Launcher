<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref } from 'vue';
import { ask } from '@tauri-apps/plugin-dialog';
import { ClipboardCheck } from 'lucide-vue-next';
import CampusHeaderSlot from '../../widgets/CampusHeaderSlot.vue';
import InlineAlert from '../../../../components/ui/InlineAlert.vue';
import { gsteApi } from '../../gsteApi';
import type { GsteAnswer, GsteAssessment, GstePreview, GsteQuestion } from '../../../../types/gste';

const list = ref<GsteAssessment[]>([]);
const preview = ref<GstePreview | null>(null);
const answers = ref<Record<string, string | string[]>>({});
const selected = ref('');
const showAll = ref(false);
const loading = ref(false);
const previewing = ref(false);
const submitting = ref(false);
const error = ref('');
const notice = ref('');
const noticeTitle = ref('');
const noticeTone = ref<'info' | 'warning' | 'error'>('info');
let previewToken = 0;

const pending = computed(() => list.value.filter((row) => !isFinished(row)));
const doneCount = computed(() => list.value.length - pending.value.length);
const visible = computed(() => {
  const rows = showAll.value ? [...list.value] : [...pending.value];
  return rows.sort((left, right) => Number(isFinished(left)) - Number(isFinished(right)));
});
const meta = computed(() =>
  preview.value
    ? `${preview.value.course} · ${preview.value.teacher || '未知教师'}`
    : `待评 ${pending.value.length} 门`,
);
const answered = computed(() => preview.value?.questions.filter(hasAnswer).length ?? 0);
const missing = computed(
  () =>
    preview.value?.questions.filter((question) => question.required && !hasAnswer(question))
      .length ?? 0,
);
const OUTCOME_TITLES: Record<string, string> = {
  submitted: '提交成功',
  failed: '提交未通过',
  unknown: '结果待确认',
  preview: '预览',
};

function isFinished(row: GsteAssessment) {
  return row.finished || row.assessment.trim().toLowerCase() === 'already';
}
function statusLabel(row: GsteAssessment) {
  return isFinished(row) ? '已评' : '待评';
}
function hasAnswer(question: GsteQuestion) {
  const value = answers.value[question.name];
  if (Array.isArray(value)) return value.length > 0;
  return typeof value === 'string' && value.trim() !== '';
}
function valueOf(name: string) {
  const value = answers.value[name];
  return typeof value === 'string' ? value : '';
}
function checked(name: string, option: string) {
  const value = answers.value[name];
  return Array.isArray(value) && value.includes(option);
}
function setAnswer(name: string, value: string) {
  answers.value[name] = value;
}
function toggleShowAll() {
  showAll.value = !showAll.value;
}
function toggle(name: string, value: string, event: Event) {
  const input = event.target as HTMLInputElement;
  const current = answers.value[name];
  const next = new Set(Array.isArray(current) ? current : []);
  if (input.checked) next.add(value);
  else next.delete(value);
  answers.value[name] = [...next];
}
function editText(name: string, event: Event) {
  const input = event.target as HTMLInputElement | HTMLTextAreaElement | HTMLSelectElement;
  answers.value[name] = input.value;
}
function initialAnswers(questions: GsteQuestion[]): Record<string, string | string[]> {
  const result: Record<string, string | string[]> = {};
  for (const question of questions) {
    if (question.kind === 'checkbox') {
      result[question.name] = question.options
        .filter((option) => option.selected)
        .map((option) => option.value);
    } else {
      result[question.name] =
        question.value || question.options.find((option) => option.selected)?.value || '';
    }
  }
  return result;
}
function buildAnswers(): GsteAnswer[] {
  const result: GsteAnswer[] = [];
  for (const question of preview.value?.questions ?? []) {
    const value = answers.value[question.name];
    if (Array.isArray(value)) {
      for (const item of value) if (item) result.push({ name: question.name, value: item });
    } else if (typeof value === 'string' && value.trim()) {
      result.push({ name: question.name, value });
    }
  }
  return result;
}

async function load() {
  loading.value = true;
  error.value = '';
  try {
    list.value = await gsteApi.list();
  } catch (e) {
    console.error('[campus] gste list', e);
    error.value = e instanceof Error ? e.message : String(e);
  } finally {
    loading.value = false;
  }
}

async function select(row: GsteAssessment) {
  if (isFinished(row)) {
    noticeTitle.value = '评教状态';
    noticeTone.value = 'info';
    notice.value = '该课程已评教，不需要再次提交。';
    return;
  }
  const token = ++previewToken;
  const previous = preview.value;
  preview.value = null;
  answers.value = {};
  selected.value = row.data_jxb_id;
  previewing.value = true;
  error.value = '';
  notice.value = '';
  noticeTitle.value = '';
  if (previous) {
    try {
      await gsteApi.cancel(previous.id);
    } catch {
      // The preview expires on its own; a local cancel failure is harmless.
    }
  }
  try {
    const result = await gsteApi.preview(row);
    if (token !== previewToken) {
      try {
        await gsteApi.cancel(result.id);
      } catch {
        // It expires on its own.
      }
      return;
    }
    preview.value = result;
    answers.value = initialAnswers(result.questions);
  } catch (e) {
    if (token === previewToken) {
      console.error('[campus] gste preview', e);
      error.value = e instanceof Error ? e.message : String(e);
      selected.value = '';
    }
  } finally {
    if (token === previewToken) previewing.value = false;
  }
}

async function submit() {
  const current = preview.value;
  if (!current || submitting.value || missing.value > 0) return;
  const confirmed = await ask(`提交「${current.course}」的评教？提交后无法在应用内撤回。`, {
    title: '提交研究生评教',
    kind: 'warning',
    okLabel: '提交',
    cancelLabel: '取消',
  });
  if (!confirmed) return;
  submitting.value = true;
  error.value = '';
  notice.value = '';
  try {
    const result = await gsteApi.submit({ id: current.id, answers: buildAnswers() }, true);
    notice.value = result.message;
    noticeTitle.value = OUTCOME_TITLES[result.status] ?? '提交结果';
    noticeTone.value =
      result.status === 'submitted' ? 'info' : result.status === 'failed' ? 'error' : 'warning';
    preview.value = null;
    selected.value = '';
    answers.value = {};
    await load();
  } catch (e) {
    console.error('[campus] gste submit', e);
    error.value = e instanceof Error ? e.message : String(e);
  } finally {
    submitting.value = false;
  }
}

async function cancelPreview() {
  previewToken += 1;
  const current = preview.value;
  preview.value = null;
  selected.value = '';
  answers.value = {};
  previewing.value = false;
  if (current) {
    try {
      await gsteApi.cancel(current.id);
    } catch {
      // The preview expires on its own.
    }
  }
}

onMounted(load);
onBeforeUnmount(() => {
  previewToken += 1;
  if (preview.value) void gsteApi.cancel(preview.value.id).catch(() => {});
});
</script>

<template>
  <CampusHeaderSlot slot="meta">
    <span v-if="meta">{{ meta }}</span>
  </CampusHeaderSlot>
  <CampusHeaderSlot slot="tools">
    <button type="button" class="cv-btn" :disabled="loading || previewing" @click="load">
      刷新
    </button>
  </CampusHeaderSlot>

  <InlineAlert v-if="error" tone="error" :title="error" />
  <InlineAlert v-if="notice" :tone="noticeTone" :title="noticeTitle">{{ notice }}</InlineAlert>

  <div
    class="cv-cols lcr"
    style="grid-template-columns: minmax(220px, 260px) minmax(0, 1fr) minmax(240px, 280px)"
  >
    <div class="cv-panel cv-list">
      <div class="cv-lh">
        待评 {{ pending.length }}
        <button type="button" class="cv-link" style="margin-left: auto" @click="toggleShowAll">
          {{ showAll ? '只看待评' : `显示已评 ${doneCount}` }}
        </button>
      </div>
      <div v-if="loading && !list.length" class="cv-lh">正在读取评教列表…</div>
      <div v-else-if="!visible.length" class="cv-empty" style="min-height: 140px">
        <ClipboardCheck :size="20" />
        <b>{{ showAll ? '没有评教记录' : '没有待评课程' }}</b>
        <span>学校开放研究生评教后，这里会显示对应课程。</span>
      </div>
      <button
        v-for="row in visible"
        :key="`${row.data_jxb_id}:${row.kcbh}`"
        type="button"
        class="gste-item"
        :class="{ on: selected === row.data_jxb_id, done: isFinished(row) }"
        @click="select(row)"
      >
        <b>{{ row.kcmc }}</b>
        <span class="s">
          {{ [row.jsxm, row.termname, statusLabel(row)].filter(Boolean).join(' · ') }}
        </span>
      </button>
    </div>

    <div class="cv-center">
      <template v-if="preview">
        <div class="cv-ch">
          <b>评教问卷</b>
          <span class="meta">
            {{ preview.questions.length }} 题 · {{ answered }} 已答 · 未提交
          </span>
        </div>
        <div class="cv-panel gste-form">
          <fieldset
            v-for="(question, index) in preview.questions"
            :key="question.name"
            class="gste-q"
          >
            <legend>
              <span class="cv-muted cv-num">{{ index + 1 }}</span>
              {{ question.view || question.name }}
              <span v-if="question.required" class="gste-req">必填</span>
            </legend>
            <div v-if="question.kind === 'radio'" class="gste-opts">
              <label v-for="option in question.options" :key="option.value" class="gste-opt">
                <input
                  type="radio"
                  :name="question.name"
                  :value="option.value"
                  :checked="valueOf(question.name) === option.value"
                  @change="setAnswer(question.name, option.value)"
                />
                <span>{{ option.label || option.value }}</span>
              </label>
            </div>
            <div v-else-if="question.kind === 'checkbox'" class="gste-opts">
              <label v-for="option in question.options" :key="option.value" class="gste-opt">
                <input
                  type="checkbox"
                  :name="question.name"
                  :value="option.value"
                  :checked="checked(question.name, option.value)"
                  @change="toggle(question.name, option.value, $event)"
                />
                <span>{{ option.label || option.value }}</span>
              </label>
            </div>
            <select
              v-else-if="question.kind === 'select'"
              class="cv-select gste-select"
              :value="valueOf(question.name)"
              @change="editText(question.name, $event)"
            >
              <option value="">请选择</option>
              <option v-for="option in question.options" :key="option.value" :value="option.value">
                {{ option.label || option.value }}
              </option>
            </select>
            <textarea
              v-else-if="question.kind === 'textarea'"
              class="gste-ta"
              maxlength="4000"
              :value="valueOf(question.name)"
              :placeholder="question.required ? '必填' : '可选'"
              @input="editText(question.name, $event)"
            ></textarea>
            <input
              v-else
              class="gste-input"
              type="text"
              maxlength="4000"
              :value="valueOf(question.name)"
              :placeholder="question.required ? '必填' : '可选'"
              @input="editText(question.name, $event)"
            />
          </fieldset>
        </div>
      </template>
      <template v-else>
        <div class="cv-ch">
          <b>研究生评教</b>
          <span class="meta">预览不会提交</span>
        </div>
        <div class="cv-empty">
          <ClipboardCheck :size="20" />
          <b>{{ previewing ? '正在读取问卷…' : '选择左侧课程' }}</b>
          <span>读取问卷只会生成预览，确认后才会向学校提交。</span>
        </div>
      </template>
    </div>

    <div class="cv-panel cv-detail">
      <template v-if="preview">
        <div class="cv-type">提交预览 <span class="cv-badge accent">未提交</span></div>
        <h3>{{ preview.course }}</h3>
        <dl class="cv-kv">
          <dt>教师</dt>
          <dd>{{ preview.teacher || '—' }}</dd>
          <dt>学期</dt>
          <dd>{{ preview.term || '—' }}</dd>
          <dt>题目</dt>
          <dd>{{ preview.questions.length }} 题 · {{ answered }} 已答</dd>
        </dl>
        <div v-if="missing" class="cv-blk">
          <p class="gste-warn">还有 {{ missing }} 道必填题未作答。</p>
        </div>
        <div class="cv-blk">
          <p>提交是写操作，只有点击确认后才会发送。结果不明时不会自动重试，请刷新列表核对。</p>
        </div>
        <div class="cv-foot">
          <button
            type="button"
            class="cv-btn primary"
            :disabled="submitting || missing > 0"
            @click="submit"
          >
            {{ submitting ? '提交中…' : '确认提交评教' }}
          </button>
          <button type="button" class="cv-btn" :disabled="submitting" @click="cancelPreview">
            取消预览
          </button>
        </div>
      </template>
      <template v-else>
        <div class="cv-type">评教说明</div>
        <dl class="cv-kv">
          <dt>待评</dt>
          <dd>{{ pending.length }} 门</dd>
          <dt>已评</dt>
          <dd>{{ doneCount }} 门</dd>
          <dt>系统</dt>
          <dd>GSTE</dd>
        </dl>
        <div class="cv-blk">
          <p>
            研究生评教由研究生教学质量评价系统提供，仅研究生账号可用。评教状态和问卷以学校系统为准。
          </p>
        </div>
        <div v-if="previewing" class="cv-blk"><p>正在读取问卷，请稍候。</p></div>
      </template>
    </div>
  </div>
</template>

<style scoped>
.gste-item {
  display: flex;
  flex-direction: column;
  gap: 2px;
  width: 100%;
  padding: 7px 8px;
  border: 0;
  border-radius: 6px;
  background: transparent;
  color: inherit;
  text-align: left;
  cursor: pointer;
}
.gste-item:hover {
  background: var(--surface-hover);
}
.gste-item.on {
  background: var(--accent-soft);
}
.gste-item.done {
  cursor: default;
  opacity: 0.6;
}
.gste-item b {
  font-size: 12.5px;
  font-weight: 500;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.gste-item .s {
  color: var(--text-tertiary);
  font-size: 11px;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.gste-form {
  padding: 6px 14px 14px;
}
.gste-q {
  margin: 0;
  padding: 12px 0;
  border: 0;
  border-bottom: 1px solid var(--control-border);
}
.gste-q:last-child {
  border-bottom: 0;
}
.gste-q legend {
  padding: 0;
  color: var(--text);
  font-size: 12.5px;
  font-weight: 500;
}
.gste-q legend .cv-num {
  margin-right: 6px;
}
.gste-req {
  margin-left: 6px;
  padding: 0 5px;
  border-radius: 999px;
  background: var(--danger-soft);
  color: var(--danger);
  font-size: 10.5px;
  font-weight: 500;
}
.gste-opts {
  display: flex;
  flex-wrap: wrap;
  gap: 6px 14px;
  margin-top: 8px;
}
.gste-opt {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  color: var(--text-secondary);
  font-size: 12px;
  cursor: pointer;
}
.gste-opt input {
  margin: 0;
  accent-color: var(--accent);
}
.gste-select {
  width: 100%;
  max-width: 420px;
  margin-top: 8px;
}
.gste-ta {
  width: 100%;
  height: 80px;
  margin-top: 8px;
  padding: 8px 10px;
  border: 1px solid var(--control-border);
  border-radius: var(--radius-sm);
  background: var(--control-bg);
  color: var(--text);
  font-size: 12px;
  line-height: 1.6;
  resize: vertical;
}
.gste-input {
  width: 100%;
  max-width: 420px;
  margin-top: 8px;
  padding: 7px 10px;
  border: 1px solid var(--control-border);
  border-radius: var(--radius-sm);
  background: var(--control-bg);
  color: var(--text);
  font-size: 12px;
}
.gste-ta:focus-visible,
.gste-input:focus-visible,
.gste-select:focus-visible {
  outline: 2px solid var(--accent);
  outline-offset: 1px;
}
.gste-warn {
  margin: 0;
  color: var(--warning);
  font-size: 12px;
}
</style>
