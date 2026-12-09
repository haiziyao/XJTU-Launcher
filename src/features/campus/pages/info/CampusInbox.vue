<script setup lang="ts">
import { computed, onMounted, ref } from 'vue';
import { ExternalLink, Inbox, KeyRound, RefreshCw } from 'lucide-vue-next';
import CampusHeaderSlot from '../../widgets/CampusHeaderSlot.vue';
import InlineAlert from '../../../../components/ui/InlineAlert.vue';
import { bridge } from '../../../../shared/bridge';
import type { SchoolQuery } from '../../../../types';

/**
 * 门户待办 / 消息 (layout v2): two read-only streams from 一网通办，grouped on
 * the left and read in the right column. Both services require the
 * `x-id-token` header taken from the 一网通办 CAS ticket. When the account has
 * no saved token the backend answers with an explicit error and this page
 * shows an "不可用" state; it never presents an empty list as if the account
 * had no items.
 *
 * The response fields are not confirmed with a live account, so the backend
 * normalises several likely keys and marks an unrecognised envelope. This page
 * shows that marker instead of guessing.
 */
interface InboxRow {
  id: string | number | null;
  title: string | null;
  summary?: string | null;
  source: string | null;
  time: string | null;
  due?: string | null;
  status?: string | number | null;
  statusName?: string | null;
  read?: boolean | null;
  url: string | null;
}
interface InboxList {
  pageIndex: number;
  pageSize: number;
  total: number;
  rows: InboxRow[];
  unparsed?: unknown;
}
type Kind = 'todos' | 'messages';

const read = <T,>(query: Record<string, unknown>, cache?: string, force = false) =>
  bridge.schoolQuery(query as unknown as SchoolQuery, cache, force) as Promise<T>;

const kind = ref<Kind>('todos');
const todos = ref<InboxRow[]>([]);
const messages = ref<InboxRow[]>([]);
const todoTotal = ref(0);
const messageTotal = ref(0);
const todoError = ref('');
const messageError = ref('');
const todoUnparsed = ref(false);
const messageUnparsed = ref(false);
const loading = ref(false);
const error = ref('');
const selectedKey = ref('');

const rowKey = (row: InboxRow, index: number) =>
  `${kind.value}:${row.id ?? `${row.title ?? 'row'}-${index}`}`;
const statusText = (row: InboxRow) => {
  if (row.statusName) return row.statusName;
  if (row.status === null || row.status === undefined || row.status === '') return '';
  return String(row.status);
};
const readText = (row: InboxRow) => (row.read === true ? '已读' : row.read === false ? '未读' : '');

const activeRows = computed(() => (kind.value === 'todos' ? todos.value : messages.value));
const activeError = computed(() => (kind.value === 'todos' ? todoError.value : messageError.value));
const activeUnparsed = computed(() =>
  kind.value === 'todos' ? todoUnparsed.value : messageUnparsed.value,
);
const selected = computed(
  () => activeRows.value.find((row, index) => rowKey(row, index) === selectedKey.value) ?? null,
);
const unavailable = computed(() => /令牌|失效/.test(activeError.value));
const portalTried = ref(false);
const meta = computed(() => {
  const todo = todoError.value ? '待办不可用' : `${todoTotal.value} 条待办`;
  const message = messageError.value ? '消息不可用' : `${messageTotal.value} 条消息`;
  return `${todo} · ${message}`;
});

function pickSelection() {
  const first = activeRows.value[0];
  selectedKey.value = first ? rowKey(first, 0) : '';
}

function pickKind(next: Kind) {
  if (kind.value === next) return;
  kind.value = next;
  error.value = '';
  pickSelection();
}

/**
 * Shape-only view of an unknown response: keys and types, never values. Used
 * to log what the portal actually returned without writing school data or
 * anything personal into the log.
 */
function shapeOf(value: unknown, depth = 0): unknown {
  if (depth > 3) return Array.isArray(value) ? 'array' : typeof value;
  if (Array.isArray(value)) return value.length ? [shapeOf(value[0], depth + 1)] : [];
  if (value && typeof value === 'object') {
    return Object.fromEntries(
      Object.entries(value as Record<string, unknown>)
        .slice(0, 40)
        .map(([key, item]) => [key, shapeOf(item, depth + 1)]),
    );
  }
  return typeof value;
}

async function loadKind(target: Kind, force: boolean) {
  try {
    const data = await read<InboxList>(
      target === 'todos' ? { type: 'portalTodos', page: 1 } : { type: 'portalMessages', page: 0 },
      target === 'todos' ? 'portalTodos' : 'portalMessages',
      force,
    );
    if (data?.unparsed) {
      // Structure plus the gateway's own status fields (code / message), never
      // the item data or anything personal.
      const envelope = data.unparsed as Record<string, unknown>;
      const status = Object.fromEntries(
        ['code', 'message', 'msg', 'error', 'timestamp', 'took']
          .filter((key) => key in envelope)
          .map((key) => {
            const value = envelope[key];
            return [key, typeof value === 'string' ? value.slice(0, 200) : value];
          }),
      );
      console.warn(
        '[campus] portal shape',
        target,
        JSON.stringify({ status, shape: shapeOf(data.unparsed) }),
      );
    }
    const rows = Array.isArray(data?.rows) ? data.rows : [];
    if (target === 'todos') {
      todos.value = rows;
      todoTotal.value = Number(data?.total ?? rows.length) || 0;
      todoUnparsed.value = Boolean(data?.unparsed);
      todoError.value = '';
    } else {
      messages.value = rows;
      messageTotal.value = Number(data?.total ?? rows.length) || 0;
      messageUnparsed.value = Boolean(data?.unparsed);
      messageError.value = '';
    }
    if (kind.value === target) pickSelection();
  } catch (e) {
    console.error('[campus] portal', target, e);
    const message = e instanceof Error ? e.message : String(e);
    if (!portalTried.value && /令牌/.test(message)) {
      portalTried.value = true;
      try {
        await bridge.refreshPortalSession();
        return await loadKind(target, true);
      } catch (refreshError) {
        console.error('[campus] portal token', refreshError);
      }
    }
    if (target === 'todos') {
      todos.value = [];
      todoTotal.value = 0;
      todoUnparsed.value = false;
      todoError.value = message;
    } else {
      messages.value = [];
      messageTotal.value = 0;
      messageUnparsed.value = false;
      messageError.value = message;
    }
  }
}

async function load(force = false) {
  loading.value = true;
  error.value = '';
  await Promise.all([loadKind('todos', force), loadKind('messages', force)]);
  loading.value = false;
  if (!selected.value) pickSelection();
}

async function openUrl(row: InboxRow | null) {
  const url = row?.url?.trim() ?? '';
  if (!url) return;
  error.value = '';
  try {
    await bridge.openUrl(url);
  } catch (e) {
    console.error('[campus] portal open', e);
    error.value = e instanceof Error ? e.message : String(e);
  }
}

onMounted(() => void load());
</script>

<template>
  <CampusHeaderSlot slot="meta">
    <span>{{ meta }}</span>
  </CampusHeaderSlot>
  <CampusHeaderSlot slot="tools">
    <button type="button" class="cv-btn" :disabled="loading" @click="load(true)">
      <RefreshCw :size="13" />刷新
    </button>
  </CampusHeaderSlot>

  <InlineAlert v-if="error" tone="error" :title="error" />

  <div class="cv-cols lcr">
    <div class="cv-panel cv-list">
      <div class="cv-lh">分类<span>条数</span></div>
      <button
        type="button"
        class="cv-item"
        :class="{ on: kind === 'todos' }"
        @click="pickKind('todos')"
      >
        <i class="cv-cs c1" aria-hidden="true"></i>
        <b>待办</b>
        <span :class="['cv-k', todoError ? 'muted' : 'accent']">
          {{ todoError ? '—' : todoTotal }}
        </span>
      </button>
      <button
        type="button"
        class="cv-item"
        :class="{ on: kind === 'messages' }"
        @click="pickKind('messages')"
      >
        <i class="cv-cs c2" aria-hidden="true"></i>
        <b>消息</b>
        <span :class="['cv-n', messageError ? 'muted' : '']">
          {{ messageError ? '—' : messageTotal }}
        </span>
      </button>

      <div class="cv-lh">来源</div>
      <div class="cv-order">
        <span class="l1">
          <b>{{ kind === 'todos' ? '办事大厅待办' : '消息中心' }}</b>
        </span>
        <span class="cv-muted">
          {{ kind === 'todos' ? 'transaction.xjtu.edu.cn' : 'message-service.xjtu.edu.cn' }}
        </span>
      </div>
      <p class="ib-note">两个服务都需要一网通办令牌，只读，不在应用内办理。</p>
    </div>

    <div class="cv-center">
      <div v-if="loading && !activeRows.length" class="cv-empty">
        <Inbox :size="22" /><b>正在读取门户数据…</b>
      </div>
      <div v-else-if="unavailable && !activeRows.length" class="cv-empty">
        <KeyRound :size="22" /><b>门户{{ kind === 'todos' ? '待办' : '消息' }}暂不可用</b>
        <span>{{ activeError }}</span>
      </div>
      <div v-else-if="activeError && !activeRows.length" class="cv-empty">
        <Inbox :size="22" /><b>没有读取成功</b><span>{{ activeError }}</span>
      </div>
      <div v-else-if="activeUnparsed" class="cv-empty">
        <Inbox :size="22" /><b>接口返回了未识别的结构</b>
        <span>学校字段尚未确认，页面不显示推测的数据。</span>
      </div>
      <div v-else-if="!activeRows.length" class="cv-empty">
        <Inbox :size="22" />
        <b>{{ kind === 'todos' ? '当前没有待办' : '当前没有消息' }}</b>
        <span>只显示学校服务返回的条目，不补占位。</span>
      </div>
      <div v-else class="cv-panel cv-tbl">
        <div class="cv-thead" style="--cols: 1fr 112px 82px">
          <span>{{ kind === 'todos' ? '待办' : '消息' }}</span
          ><span>来源</span>
          <span class="cv-r">{{ kind === 'todos' ? '状态' : '时间' }}</span>
        </div>
        <button
          v-for="(row, index) in activeRows"
          :key="rowKey(row, index)"
          type="button"
          class="cv-tr"
          style="--cols: 1fr 112px 82px"
          :class="{ sel: selectedKey === rowKey(row, index) }"
          @click="selectedKey = rowKey(row, index)"
        >
          <span class="c">
            <i class="cv-cs c2" aria-hidden="true"></i>
            <span class="cv-tt">
              <span class="cv-ellip">{{ row.title || '未命名条目' }}</span>
              <small>{{ row.summary || row.time || '—' }}</small>
            </span>
          </span>
          <span class="cv-sec cv-ellip">{{ row.source || '—' }}</span>
          <span class="cv-r cv-muted">
            {{ kind === 'todos' ? statusText(row) || '—' : row.time || '—' }}
          </span>
        </button>
      </div>
    </div>

    <div class="cv-panel cv-detail">
      <template v-if="selected">
        <div class="cv-type">
          {{ kind === 'todos' ? '待办' : '消息' }}
          <template v-if="selected.source"> · {{ selected.source }}</template>
          <span v-if="readText(selected)" class="cv-badge accent">{{ readText(selected) }}</span>
        </div>
        <h3>{{ selected.title || '未命名条目' }}</h3>
        <dl class="cv-kv">
          <dt>来源</dt>
          <dd>{{ selected.source || '—' }}</dd>
          <dt>时间</dt>
          <dd class="cv-num">{{ selected.time || '—' }}</dd>
          <template v-if="kind === 'todos'">
            <dt>截止</dt>
            <dd class="cv-num">{{ selected.due || '—' }}</dd>
            <dt>状态</dt>
            <dd>{{ statusText(selected) || '—' }}</dd>
          </template>
        </dl>
        <div v-if="selected.summary" class="cv-blk">
          <h4>内容</h4>
          <p class="ib-summary">{{ selected.summary }}</p>
        </div>
        <div class="cv-blk">
          <p>应用内只读。办理或查看完整内容请到一网通办网页操作。</p>
        </div>
        <div v-if="selected.url" class="cv-foot">
          <button type="button" class="cv-btn primary" @click="openUrl(selected)">
            <ExternalLink :size="13" />在浏览器中打开
          </button>
        </div>
      </template>
      <div v-else class="cv-placeholder">
        <Inbox :size="18" />
        选择左侧一条{{ kind === 'todos' ? '待办' : '消息' }}查看详情。
      </div>
    </div>
  </div>
</template>

<style scoped>
.ib-note {
  margin: 6px 8px 0;
  color: var(--text-tertiary);
  font-size: 11px;
  line-height: 1.6;
}
.ib-summary {
  white-space: pre-wrap;
  word-break: break-word;
}
</style>
