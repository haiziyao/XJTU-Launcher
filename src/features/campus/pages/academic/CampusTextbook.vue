<script setup lang="ts">
import { computed, ref } from 'vue';
import { BookOpen, Search } from 'lucide-vue-next';
import { invoke } from '@tauri-apps/api/core';
import CampusHeaderSlot from '../../widgets/CampusHeaderSlot.vue';
import InlineAlert from '../../../../components/ui/InlineAlert.vue';
import { applyCached, cacheName } from '../../../../shared/cache';
import { siteQuery } from '../../campusSession';
import { updatedInfo } from '../../../../shared/domain';
import type { SchoolQuery } from '../../../../types';

/**
 * 教材 (layout v2): one search box in the header and a single result table.
 * The textbook centre keeps its own 超星 SSO session, so a missing session is
 * renewed through `refresh_textbook_session` once and the query is retried.
 * This page only reads the public search result; the electronic reader is
 * out of scope.
 */
interface TextbookRow {
  id: string;
  appId: string;
  engineInstanceId: string;
  title: string;
  author: string;
  content: string;
  isbn: string | null;
}
interface TextbookPage {
  keyword: string;
  page: number;
  pageSize: number;
  total: number | null;
  hasMore: boolean;
  rows: TextbookRow[];
}

const keyword = ref('');
const page = ref(1);
const rows = ref<TextbookRow[]>([]);
const total = ref<number | null>(null);
const hasMore = ref(false);
const searched = ref(false);
const loading = ref(false);
const loadedAt = ref<number | null>(null);
const error = ref('');
const copied = ref('');
let timer = 0;

const summary = computed(() => {
  if (!searched.value) return '';
  if (total.value != null) return `${total.value} 条`;
  return rows.value.length ? `本页 ${rows.value.length} 条` : '';
});
const meta = computed(() =>
  [summary.value, loadedAt.value ? `更新于 ${updatedInfo(loadedAt.value)}` : '']
    .filter(Boolean)
    .join(' · '),
);

function apply(value: TextbookPage) {
  rows.value = value.rows;
  total.value = value.total;
  hasMore.value = value.hasMore;
  searched.value = true;
}

async function load(force = false) {
  const query = keyword.value.trim();
  if (!query) {
    rows.value = [];
    total.value = null;
    hasMore.value = false;
    searched.value = false;
    error.value = '';
    return;
  }
  loading.value = true;
  error.value = '';
  const params = { keyword: query, page: page.value };
  try {
    await applyCached<TextbookPage>('textbooks', params, apply);
    const payload = { type: 'textbookSearch', ...params } as unknown as SchoolQuery;
    const data = await siteQuery<TextbookPage>(
      payload,
      'textbook',
      () => invoke<boolean>('refresh_textbook_session'),
      cacheName('textbooks', params),
      force,
    );
    apply(data);
    loadedAt.value = Date.now();
  } catch (e) {
    console.error('[campus] textbook', e);
    error.value = e instanceof Error ? e.message : String(e);
  } finally {
    loading.value = false;
  }
}

function onQuery(value: string) {
  keyword.value = value;
  page.value = 1;
  window.clearTimeout(timer);
  timer = window.setTimeout(() => void load(), 320);
}

function changePage(next: number) {
  if (next < 1 || loading.value) return;
  page.value = next;
  void load();
}

async function copy(value: string | null | undefined) {
  if (!value) return;
  try {
    await navigator.clipboard.writeText(value);
    copied.value = value;
    window.setTimeout(() => {
      if (copied.value === value) copied.value = '';
    }, 1500);
  } catch {
    // Clipboard access can be denied; the value stays visible.
  }
}
</script>

<template>
  <CampusHeaderSlot slot="meta">
    <span v-if="meta">{{ meta }}</span>
  </CampusHeaderSlot>
  <CampusHeaderSlot slot="tools">
    <label class="cv-search">
      <Search :size="13" aria-hidden="true" />
      <input
        :value="keyword"
        type="search"
        placeholder="课程、书名或 ISBN"
        aria-label="搜索教材"
        spellcheck="false"
        @input="onQuery(($event.target as HTMLInputElement).value)"
      />
    </label>
    <button type="button" class="cv-btn" :disabled="loading || !keyword.trim()" @click="load(true)">
      刷新
    </button>
  </CampusHeaderSlot>

  <InlineAlert v-if="error" tone="error" :title="error" />

  <div class="cv-center textbook-body">
    <div v-if="!keyword.trim()" class="cv-empty">
      <BookOpen :size="22" />
      <b>搜索教材</b>
      <span>输入课程名、书名或 ISBN，查询教材中心的公开书目。</span>
    </div>
    <div v-else-if="loading && !rows.length" class="cv-empty">
      <BookOpen :size="22" /><b>正在检索教材…</b>
    </div>
    <div v-else-if="searched && !rows.length" class="cv-empty">
      <BookOpen :size="22" /><b>没有找到相关教材</b>
      <span>换一个课程名、书名或 ISBN 试试。</span>
    </div>
    <div v-else-if="rows.length" class="cv-panel cv-tbl">
      <div class="cv-thead" style="--cols: minmax(220px, 1.5fr) 130px 140px">
        <span>教材</span>
        <span>作者</span>
        <span>ISBN</span>
      </div>
      <div
        v-for="row in rows"
        :key="`${row.id}-${row.appId}-${row.engineInstanceId}-${row.title}`"
        class="cv-tr textbook-row"
        style="--cols: minmax(220px, 1.5fr) 130px 140px"
      >
        <span class="c">
          <span class="cv-tt">
            <span class="cv-ellip">{{ row.title || '未命名教材' }}</span>
            <small v-if="row.content">{{ row.content }}</small>
          </span>
        </span>
        <span class="cv-sec cv-ellip">{{ row.author || '—' }}</span>
        <span class="isbn">
          <template v-if="row.isbn">
            <span class="cv-num cv-ellip">{{ row.isbn }}</span>
            <button type="button" class="cv-link" @click="copy(row.isbn)">
              {{ copied === row.isbn ? '已复制' : '复制' }}
            </button>
          </template>
          <span v-else class="cv-muted">—</span>
        </span>
      </div>
    </div>

    <div v-if="searched && rows.length" class="cv-pager">
      <button
        type="button"
        class="cv-btn sm"
        :disabled="page <= 1 || loading"
        @click="changePage(page - 1)"
      >
        上一页
      </button>
      <span>
        第 {{ page }} 页<template v-if="total != null"> · 共 {{ total }} 条</template>
      </span>
      <button
        type="button"
        class="cv-btn sm"
        :disabled="loading || !hasMore"
        @click="changePage(page + 1)"
      >
        下一页
      </button>
    </div>
  </div>
</template>

<style scoped>
.textbook-body {
  flex: 1;
  min-height: 0;
}
.textbook-row {
  height: auto;
  min-height: 42px;
  padding-top: 6px;
  padding-bottom: 6px;
}
.textbook-row .cv-tt small {
  display: -webkit-box;
  overflow: hidden;
  white-space: normal;
  line-height: 1.5;
  -webkit-box-orient: vertical;
  -webkit-line-clamp: 2;
}
.isbn {
  display: flex;
  align-items: center;
  gap: 6px;
  min-width: 0;
}
.cv-pager {
  display: flex;
  align-items: center;
  justify-content: center;
  gap: 12px;
  padding: 8px 2px 0;
  color: var(--text-tertiary);
  font-size: 11.5px;
  font-variant-numeric: tabular-nums;
}
</style>
