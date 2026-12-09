<script setup lang="ts">
import { computed, onMounted, ref, watch } from 'vue';
import { CalendarDays, FileText, PlaneTakeoff, RefreshCw } from 'lucide-vue-next';
import { invoke } from '@tauri-apps/api/core';
import CampusHeaderSlot from '../../widgets/CampusHeaderSlot.vue';
import InlineAlert from '../../../../components/ui/InlineAlert.vue';
import { bridge } from '../../../../shared/bridge';
import type { SchoolQuery } from '../../../../types';

/**
 * 请假 (layout v2): the semester window and the account's applications on the
 * left/centre, the application form or one record on the right. Submitting,
 * withdrawing and cancelling are writes: the first click only previews, the
 * second one confirms. No write is retried automatically because the school's
 * answer may be unknown after a network failure.
 *
 * The leave service shares the attendance business token. The Query variants
 * and write commands used here are wired by `school/mod.rs`, `queries.rs` and
 * `commands/school.rs`; until that wiring lands the page reports the backend's
 * error instead of showing made-up rows.
 */
interface LeaveRow {
  id: string | number | null;
  type: string | null;
  typeName: string | null;
  status: string | number | null;
  statusName: string | null;
  start: string | null;
  end: string | null;
  days: string | number | null;
  reason: string | null;
  currentNode: string | null;
  created: string | null;
  canWithdraw: boolean | null;
  canCancel: boolean | null;
}
interface LeaveList {
  page: number;
  total: number;
  rows: LeaveRow[];
  unparsed?: unknown;
}
interface SemesterWindow {
  startDate?: string;
  semesterStart?: string;
  start?: string;
  beginDate?: string;
  endDate?: string;
  semesterEnd?: string;
  end?: string;
  finishDate?: string;
  semesterName?: string;
  name?: string;
  [key: string]: unknown;
}
interface FlowField {
  label: string;
  required: boolean;
}
type LeaveKind = 'SICK' | 'PERSONAL';

const KIND_NAME: Record<LeaveKind, string> = { SICK: '病假', PERSONAL: '事假' };
const KINDS: LeaveKind[] = ['SICK', 'PERSONAL'];

const read = <T,>(query: Record<string, unknown>, cache?: string, force = false) =>
  bridge.schoolQuery(query as unknown as SchoolQuery, cache, force) as Promise<T>;

const windowInfo = ref<SemesterWindow | null>(null);
const rows = ref<LeaveRow[]>([]);
const total = ref(0);
const flow = ref<Record<string, unknown> | null>(null);
const flowError = ref('');
const loading = ref(true);
const busy = ref(false);
const error = ref('');
const notice = ref('');
const unparsed = ref(false);
const listFailed = ref(false);
const mode = ref<'apply' | 'detail'>('apply');
const selectedId = ref<string | null>(null);
const stage = ref<'idle' | 'confirm'>('idle');
const preview = ref<Record<string, unknown> | null>(null);
const pending = ref<{ kind: 'withdraw' | 'cancel'; id: string } | null>(null);

const form = ref({
  leaveType: 'SICK' as LeaveKind,
  startTime: '',
  endTime: '',
  reason: '',
  destination: '',
  contactPhone: '',
});

const selected = computed(
  () => rows.value.find((row) => String(row.id ?? '') === selectedId.value) ?? null,
);
const windowText = computed(() => {
  const source = windowInfo.value;
  if (!source) return '学期窗口字段尚未确认';
  const pick = (keys: string[]) => {
    for (const key of keys) {
      const value = source[key];
      if (typeof value === 'string' && value.trim()) return value.trim();
    }
    return '';
  };
  const start = pick(['startDate', 'semesterStart', 'start', 'beginDate']);
  const end = pick(['endDate', 'semesterEnd', 'end', 'finishDate']);
  if (start || end) return `${start || '—'} 至 ${end || '—'}`;
  return '学校已返回学期窗口，字段尚未确认';
});
const title = computed(() => {
  const name = windowInfo.value?.semesterName ?? windowInfo.value?.name;
  return typeof name === 'string' && name.trim() ? name.trim() : '请假';
});
const flowFields = computed<FlowField[]>(() => {
  const fields = flow.value?.fields;
  if (!Array.isArray(fields)) return [];
  return fields
    .map((field) => {
      if (!field || typeof field !== 'object') return null;
      const item = field as Record<string, unknown>;
      const label = [item.label, item.title, item.name].find(
        (value): value is string => typeof value === 'string' && value.trim() !== '',
      );
      return label ? { label, required: item.required === true } : null;
    })
    .filter((field): field is FlowField => field !== null);
});
const meta = computed(() => {
  const count = `${total.value} 条申请`;
  return `${title.value} · ${count}`;
});
const previewMessage = computed(() => {
  const message = preview.value?.message;
  return typeof message === 'string' && message.trim() ? message.trim() : '';
});

const idOf = (row: LeaveRow) => String(row.id ?? '');
const kindOf = (row: LeaveRow): string => {
  const value = String(row.type ?? '').toUpperCase();
  return value === 'SICK' || value === 'PERSONAL' ? KIND_NAME[value] : row.typeName || '请假';
};
const statusText = (row: LeaveRow) =>
  row.statusName || (row.status === null || row.status === '' ? '未知' : String(row.status));
const when = (value: string | null) => (value ? value.replace('T', ' ') : '—');

function resetForm() {
  form.value = {
    leaveType: 'SICK',
    startTime: '',
    endTime: '',
    reason: '',
    destination: '',
    contactPhone: '',
  };
  stage.value = 'idle';
  preview.value = null;
}

function requestBody() {
  return {
    leaveType: form.value.leaveType,
    startTime: form.value.startTime.trim(),
    endTime: form.value.endTime.trim(),
    reason: form.value.reason.trim(),
    destination: form.value.destination.trim(),
    contactPhone: form.value.contactPhone.trim(),
  };
}

async function loadFlow(force = false) {
  flowError.value = '';
  try {
    flow.value = await read<Record<string, unknown>>(
      { type: 'leaveFlowPreview', leaveType: form.value.leaveType },
      `leaveFlow:${form.value.leaveType}`,
      force,
    );
  } catch (e) {
    flow.value = null;
    flowError.value = e instanceof Error ? e.message : String(e);
  }
}

async function load(force = false) {
  loading.value = true;
  error.value = '';
  const [info, list] = await Promise.allSettled([
    read<SemesterWindow>({ type: 'leaveWindow' }, 'leaveWindow', force),
    read<LeaveList>({ type: 'leaves', page: 1, status: null }, 'leaves', force),
  ]);
  if (info.status === 'fulfilled') {
    windowInfo.value = info.value ?? null;
  } else {
    console.error('[campus] leave window', info.reason);
    error.value = info.reason instanceof Error ? info.reason.message : String(info.reason);
  }
  if (list.status === 'fulfilled') {
    const value = list.value;
    rows.value = Array.isArray(value?.rows) ? value.rows : [];
    total.value = Number(value?.total ?? rows.value.length) || 0;
    unparsed.value = Boolean(value?.unparsed);
    listFailed.value = false;
    if (mode.value === 'detail' && !selected.value) {
      mode.value = 'apply';
      selectedId.value = null;
    }
  } else {
    console.error('[campus] leave list', list.reason);
    rows.value = [];
    total.value = 0;
    unparsed.value = false;
    listFailed.value = true;
    error.value = list.reason instanceof Error ? list.reason.message : String(list.reason);
  }
  await loadFlow(force);
  loading.value = false;
}

function newApply() {
  mode.value = 'apply';
  selectedId.value = null;
  pending.value = null;
  notice.value = '';
  error.value = '';
  resetForm();
}

function useKind(kind: LeaveKind) {
  newApply();
  form.value.leaveType = kind;
}

function openRow(row: LeaveRow) {
  if (!idOf(row)) return;
  selectedId.value = idOf(row);
  mode.value = 'detail';
  pending.value = null;
  stage.value = 'idle';
  notice.value = '';
  error.value = '';
}

async function previewApply() {
  error.value = '';
  notice.value = '';
  if (!form.value.startTime || !form.value.endTime) {
    error.value = '请选择请假的开始与结束时间';
    return;
  }
  if (!form.value.reason.trim()) {
    error.value = '请填写请假事由';
    return;
  }
  busy.value = true;
  try {
    preview.value = await invoke<Record<string, unknown>>('school_leave_apply', {
      request: requestBody(),
      confirm: false,
    });
    stage.value = 'confirm';
  } catch (e) {
    console.error('[campus] leave preview', e);
    error.value = e instanceof Error ? e.message : String(e);
    stage.value = 'idle';
  } finally {
    busy.value = false;
  }
}

async function submitApply() {
  busy.value = true;
  error.value = '';
  try {
    await invoke('school_leave_apply', { request: requestBody(), confirm: true });
    notice.value = '请假申请已提交，请以学校的审批状态为准。';
    resetForm();
    await load(true);
  } catch (e) {
    // The school may have accepted the request before the response was lost;
    // never retry here, and tell the user to check the school's page.
    console.error('[campus] leave submit', e);
    error.value = e instanceof Error ? e.message : String(e);
    stage.value = 'idle';
  } finally {
    busy.value = false;
  }
}

async function previewChange(kind: 'withdraw' | 'cancel', row: LeaveRow) {
  const id = idOf(row);
  if (!id) return;
  busy.value = true;
  error.value = '';
  notice.value = '';
  try {
    await invoke(`school_leave_${kind}`, { id, confirm: false });
    pending.value = { kind, id };
  } catch (e) {
    console.error('[campus] leave change preview', kind, e);
    error.value = e instanceof Error ? e.message : String(e);
  } finally {
    busy.value = false;
  }
}

async function confirmChange() {
  const action = pending.value;
  if (!action) return;
  busy.value = true;
  error.value = '';
  try {
    await invoke(`school_leave_${action.kind}`, { id: action.id, confirm: true });
    notice.value =
      action.kind === 'withdraw'
        ? '已发送撤回请求，请刷新后以学校状态为准。'
        : '已发送取消请求，请刷新后以学校状态为准。';
    pending.value = null;
    await load(true);
  } catch (e) {
    console.error('[campus] leave change', action.kind, e);
    error.value = e instanceof Error ? e.message : String(e);
    pending.value = null;
  } finally {
    busy.value = false;
  }
}

watch(
  () => form.value.leaveType,
  () => void loadFlow(),
);

onMounted(() => void load());
</script>

<template>
  <CampusHeaderSlot slot="meta">
    <span v-if="meta">{{ meta }}</span>
    <span v-if="unparsed" class="cv-due-soon">· 记录结构未确认</span>
  </CampusHeaderSlot>
  <CampusHeaderSlot slot="tools">
    <button type="button" class="cv-btn" :disabled="loading" @click="load(true)">
      <RefreshCw :size="13" />刷新
    </button>
  </CampusHeaderSlot>

  <InlineAlert v-if="error" tone="error" :title="error" />
  <InlineAlert v-if="notice" tone="info" :title="notice" />

  <div class="cv-cols lcr">
    <div class="cv-panel cv-list">
      <div class="cv-lh">学期窗口</div>
      <div class="cv-order">
        <span class="l1"
          ><b>{{ windowText }}</b></span
        >
        <span class="cv-muted">{{ title }}</span>
      </div>

      <div class="cv-lh">操作</div>
      <button
        type="button"
        class="cv-item plain"
        :class="{ on: mode === 'apply' && stage === 'idle' }"
        @click="newApply"
      >
        <b>新建请假</b>
      </button>
      <button
        v-for="kind in KINDS"
        :key="kind"
        type="button"
        class="cv-item plain"
        :class="{ on: form.leaveType === kind && mode === 'apply' }"
        @click="useKind(kind)"
      >
        <b>{{ KIND_NAME[kind] }}</b>
      </button>

      <div class="cv-lh">
        本学期申请<span>共 {{ total }} 条</span>
      </div>
      <div v-if="!rows.length && !loading" class="cv-empty compact">
        <FileText :size="18" /><b>没有读到请假记录</b>
      </div>
    </div>

    <div class="cv-center">
      <div v-if="loading && !rows.length" class="cv-empty">
        <CalendarDays :size="22" /><b>正在读取请假记录…</b>
      </div>
      <div v-else-if="unparsed" class="cv-empty">
        <CalendarDays :size="22" /><b>请假记录结构尚未确认</b>
        <span>学校返回了无法识别的列表结构，页面不显示推测的数据。</span>
      </div>
      <div v-else-if="listFailed && !rows.length" class="cv-empty">
        <CalendarDays :size="22" /><b>请假记录没有读取成功</b><span>{{ error }}</span>
      </div>
      <div v-else-if="!rows.length" class="cv-empty">
        <CalendarDays :size="22" /><b>本学期没有请假记录</b>
        <span>可以从右上角的「新建请假」开始。</span>
      </div>
      <div v-else class="cv-panel cv-tbl">
        <div class="cv-thead" style="--cols: 1fr 104px 78px">
          <span>事由</span><span>起止</span><span class="cv-r">状态</span>
        </div>
        <button
          v-for="row in rows"
          :key="idOf(row)"
          type="button"
          class="cv-tr"
          style="--cols: 1fr 104px 78px"
          :class="{ sel: selectedId === idOf(row) }"
          @click="openRow(row)"
        >
          <span class="c">
            <i class="cv-cs c1" aria-hidden="true"></i>
            <span class="cv-tt">
              <span class="cv-ellip">{{ row.reason || '未填写事由' }}</span>
              <small>{{ kindOf(row) }}</small>
            </span>
          </span>
          <span class="cv-num">{{ when(row.start) }}</span>
          <span class="cv-r">
            <span class="cv-badge accent">{{ statusText(row) }}</span>
          </span>
        </button>
      </div>
    </div>

    <div class="cv-panel cv-detail">
      <template v-if="mode === 'apply'">
        <div class="cv-type">
          新建请假
          <span class="cv-badge accent">{{ KIND_NAME[form.leaveType] }}</span>
        </div>

        <template v-if="stage === 'idle'">
          <dl class="cv-kv">
            <dt>类型</dt>
            <dd>
              <select v-model="form.leaveType" class="cv-select" aria-label="请假类型">
                <option value="SICK">病假</option>
                <option value="PERSONAL">事假</option>
              </select>
            </dd>
            <dt>开始</dt>
            <dd>
              <input
                v-model="form.startTime"
                class="lv-input"
                type="datetime-local"
                aria-label="请假开始时间"
              />
            </dd>
            <dt>结束</dt>
            <dd>
              <input
                v-model="form.endTime"
                class="lv-input"
                type="datetime-local"
                aria-label="请假结束时间"
              />
            </dd>
            <dt>去向</dt>
            <dd>
              <input
                v-model="form.destination"
                class="lv-input"
                maxlength="128"
                placeholder="可选"
                aria-label="请假去向"
              />
            </dd>
            <dt>电话</dt>
            <dd>
              <input
                v-model="form.contactPhone"
                class="lv-input"
                maxlength="128"
                placeholder="可选"
                aria-label="联系电话"
              />
            </dd>
          </dl>
          <div class="cv-blk">
            <h4>事由</h4>
            <textarea
              v-model="form.reason"
              class="lv-ta"
              maxlength="2000"
              placeholder="说明请假原因"
              aria-label="请假事由"
            ></textarea>
          </div>
          <div class="cv-blk">
            <h4>流程说明</h4>
            <p v-if="flowError" class="cv-muted">{{ flowError }}</p>
            <ul v-else-if="flowFields.length" class="lv-fields">
              <li v-for="field in flowFields" :key="field.label">
                {{ field.label }}<span v-if="field.required">必填</span>
              </li>
            </ul>
            <p v-else>学校返回了请假流程说明，字段尚未确认。</p>
          </div>
          <div class="cv-foot">
            <button type="button" class="cv-btn primary" :disabled="busy" @click="previewApply">
              预览申请
            </button>
          </div>
        </template>

        <template v-else>
          <div class="cv-type">
            提交预览
            <span class="cv-badge accent">未提交</span>
          </div>
          <h3>{{ KIND_NAME[form.leaveType] }} · {{ form.reason || '未填写事由' }}</h3>
          <dl class="cv-kv">
            <dt>开始</dt>
            <dd>{{ when(form.startTime) }}</dd>
            <dt>结束</dt>
            <dd>{{ when(form.endTime) }}</dd>
            <dt>去向</dt>
            <dd>{{ form.destination || '未填写' }}</dd>
            <dt>电话</dt>
            <dd>{{ form.contactPhone || '未填写' }}</dd>
          </dl>
          <div class="cv-blk">
            <h4>学校流程</h4>
            <ul v-if="flowFields.length" class="lv-fields">
              <li v-for="field in flowFields" :key="field.label">
                {{ field.label }}<span v-if="field.required">必填</span>
              </li>
            </ul>
            <p v-else-if="previewMessage">{{ previewMessage }}</p>
            <p v-else>预览阶段没有提交。确认后才会把这条申请发送给学校。</p>
          </div>
          <div class="cv-foot">
            <button type="button" class="cv-btn primary" :disabled="busy" @click="submitApply">
              {{ busy ? '提交中…' : '确认提交' }}
            </button>
            <button type="button" class="cv-btn" :disabled="busy" @click="stage = 'idle'">
              返回修改
            </button>
          </div>
        </template>
      </template>

      <template v-else-if="selected">
        <div class="cv-type">
          {{ kindOf(selected) }} · 请假
          <span class="cv-badge accent">{{ statusText(selected) }}</span>
        </div>
        <h3>{{ selected.reason || '未填写事由' }}</h3>
        <dl class="cv-kv">
          <dt>开始</dt>
          <dd>{{ when(selected.start) }}</dd>
          <dt>结束</dt>
          <dd>{{ when(selected.end) }}</dd>
          <dt>天数</dt>
          <dd>{{ selected.days ?? '—' }}</dd>
          <dt>当前环节</dt>
          <dd>{{ selected.currentNode || '—' }}</dd>
          <dt>提交</dt>
          <dd class="cv-num">{{ when(selected.created) }}</dd>
        </dl>

        <InlineAlert
          v-if="pending"
          tone="warning"
          :title="
            pending?.kind === 'withdraw'
              ? '再点一次才会撤回这条申请'
              : '再点一次才会取消这条申请，结果以学校状态为准'
          "
        />
        <div class="cv-foot">
          <template v-if="pending">
            <button type="button" class="cv-btn primary" :disabled="busy" @click="confirmChange">
              {{ busy ? '提交中…' : '确认提交' }}
            </button>
            <button type="button" class="cv-btn" :disabled="busy" @click="pending = null">
              放弃
            </button>
          </template>
          <template v-else>
            <button
              v-if="selected.canWithdraw === true"
              type="button"
              class="cv-btn"
              :disabled="busy"
              @click="previewChange('withdraw', selected)"
            >
              撤回申请
            </button>
            <button
              v-if="selected.canCancel === true"
              type="button"
              class="cv-btn danger"
              :disabled="busy"
              @click="previewChange('cancel', selected)"
            >
              取消申请
            </button>
            <span
              v-if="selected.canWithdraw !== true && selected.canCancel !== true"
              class="cv-muted"
            >
              学校当前没有开放撤回或取消。
            </span>
          </template>
        </div>
      </template>

      <div v-else class="cv-placeholder">
        <PlaneTakeoff :size="18" />
        选择左侧一条申请查看详情，或从「新建请假」开始。
      </div>
    </div>
  </div>
</template>

<style scoped>
.lv-input {
  width: 100%;
  height: 28px;
  padding: 0 10px;
  border: 1px solid var(--control-border);
  border-radius: var(--radius-sm);
  background: var(--control-bg);
  color: var(--text);
  font-size: 12px;
}
.lv-input:focus-visible {
  outline: 2px solid var(--accent);
  outline-offset: 1px;
}
.lv-ta {
  height: 86px;
  padding: 8px 10px;
  border: 1px solid var(--control-border);
  border-radius: var(--radius-sm);
  background: var(--control-bg);
  color: var(--text);
  font-size: 12px;
  line-height: 1.6;
  resize: vertical;
}
.lv-ta:focus-visible {
  outline: 2px solid var(--accent);
  outline-offset: 1px;
}
.lv-fields {
  display: flex;
  flex-direction: column;
  gap: 4px;
  margin: 0;
  padding: 0;
  list-style: none;
  color: var(--text-secondary);
  font-size: 12px;
}
.lv-fields li {
  display: flex;
  gap: 6px;
}
.lv-fields li span {
  color: var(--warning);
  font-size: 11px;
}
</style>
