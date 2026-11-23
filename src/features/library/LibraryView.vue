<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref } from 'vue';
import {
  ArrowLeft,
  Check,
  Database,
  Download,
  Eye,
  ExternalLink,
  FileText,
  LoaderCircle,
  RefreshCw,
  Search,
  TriangleAlert,
} from 'lucide-vue-next';
import { bridge } from '../../shared/bridge';
import type { LibraryEntry, LibraryFacets, LibraryOverview } from '../../types';
import PageHeader from '../../components/ui/PageHeader.vue';
import EmptyState from '../../components/ui/EmptyState.vue';
import UiButton from '../../components/ui/UiButton.vue';

const PAGE = 100;

const overview = ref<LibraryOverview | null>(null);
const facets = ref<LibraryFacets>({ exts: [], folders: [], sources: [] });
const items = ref<LibraryEntry[]>([]);
const total = ref(0);
const loading = ref(true);
const refreshing = ref(false);
const searching = ref(false);
const error = ref('');
const refreshError = ref('');
const query = ref('');
const activeExt = ref('');
const activeSource = ref('');
const selected = ref<LibraryEntry | null>(null);
const fileBusy = ref<'preview' | 'download' | null>(null);
const fileError = ref('');
const savedPath = ref('');

let searchTimer = 0;

const hasIndex = computed(() => (overview.value?.files ?? 0) > 0);
const sourceName = computed(() => {
  const map = new Map<string, string>();
  for (const source of overview.value?.sources ?? []) map.set(source.id, source.name);
  return map;
});
const sources = computed(() =>
  (facets.value.sources ?? []).map(([id, count]) => ({
    id,
    label: sourceName.value.get(id) ?? id,
    count,
  })),
);
const exts = computed(() => [
  { id: '', label: '全部', count: overview.value?.files ?? 0 },
  ...facets.value.exts.slice(0, 6).map(([ext, count]) => ({
    id: ext,
    label: ext.toUpperCase(),
    count,
  })),
]);
const synced = computed(() => {
  const at = overview.value?.fetchedAt ?? 0;
  if (!at) return '未同步';
  return `同步于 ${new Date(at * 1000).toLocaleDateString('zh-CN')}`;
});
const selectedSource = computed(() => {
  if (!selected.value) return null;
  return overview.value?.sources.find((source) => source.id === selected.value?.sourceId) ?? null;
});
const selectedKind = computed(() => {
  if (!selected.value) return '';
  return (
    { direct: '直接下载', page: '网页链接', instructions: '按说明获取' }[
      selected.value.download.kind
    ] ?? ''
  );
});

function sizeText(bytes: number): string {
  if (bytes >= 1024 ** 3) return `${(bytes / 1024 ** 3).toFixed(2)} GB`;
  if (bytes >= 1024 ** 2) return `${(bytes / 1024 ** 2).toFixed(1)} MB`;
  if (bytes >= 1024) return `${Math.round(bytes / 1024)} KB`;
  return `${bytes} B`;
}

async function loadResults() {
  searching.value = true;
  try {
    const page = await bridge.librarySearch({
      query: query.value.trim(),
      source: activeSource.value || undefined,
      ext: activeExt.value || undefined,
      offset: 0,
      limit: PAGE,
    });
    items.value = page.items;
    total.value = page.total;
    error.value = '';
  } catch (reason) {
    error.value = String(reason);
  } finally {
    searching.value = false;
  }
}

async function loadFacets() {
  try {
    facets.value = await bridge.libraryFacets();
  } catch {
    facets.value = { exts: [], folders: [], sources: [] };
  }
}

async function refresh() {
  refreshing.value = true;
  refreshError.value = '';
  try {
    overview.value = await bridge.libraryRefresh();
    await loadFacets();
    await loadResults();
  } catch (reason) {
    refreshError.value = String(reason);
  } finally {
    refreshing.value = false;
  }
}

async function loadMore() {
  if (searching.value || items.value.length >= total.value) return;
  searching.value = true;
  try {
    const page = await bridge.librarySearch({
      query: query.value.trim(),
      source: activeSource.value || undefined,
      ext: activeExt.value || undefined,
      offset: items.value.length,
      limit: PAGE,
    });
    items.value = [...items.value, ...page.items];
  } catch (reason) {
    error.value = String(reason);
  } finally {
    searching.value = false;
  }
}

function onQuery(value: string) {
  query.value = value;
  window.clearTimeout(searchTimer);
  searchTimer = window.setTimeout(() => void loadResults(), 220);
}

function pickExt(ext: string) {
  activeExt.value = ext;
  void loadResults();
}

function pickSource(source: string) {
  activeSource.value = source;
  void loadResults();
}

function openEntry(entry: LibraryEntry) {
  selected.value = entry;
  fileBusy.value = null;
  fileError.value = '';
  savedPath.value = '';
}

async function preview(entry: LibraryEntry) {
  if (fileBusy.value) return;
  fileBusy.value = 'preview';
  fileError.value = '';
  savedPath.value = '';
  try {
    const link = await bridge.libraryFileUrl(entry.id);
    await bridge.openUrl(link.url);
  } catch (reason) {
    fileError.value = String(reason);
  } finally {
    fileBusy.value = null;
  }
}

async function download(entry: LibraryEntry) {
  if (fileBusy.value) return;
  fileBusy.value = 'download';
  fileError.value = '';
  savedPath.value = '';
  try {
    const saved = await bridge.librarySaveFile(entry.id);
    savedPath.value = saved.path;
  } catch (reason) {
    fileError.value = String(reason);
  } finally {
    fileBusy.value = null;
  }
}

function openLanding(entry: LibraryEntry) {
  if (!entry.download.url) return;
  void bridge.openUrl(entry.download.url);
}

onMounted(async () => {
  try {
    overview.value = await bridge.libraryOverview();
  } catch (reason) {
    error.value = String(reason);
    loading.value = false;
    return;
  }
  if (overview.value.stale) {
    // A first run has nothing to show; a stale index still renders the cached
    // rows while the refresh runs.
    await refresh();
  } else {
    await loadFacets();
    await loadResults();
  }
  loading.value = false;
});

onBeforeUnmount(() => window.clearTimeout(searchTimer));
</script>

<template>
  <section class="desktop-page library-page">
    <PageHeader title="资料库" description="多来源资料索引：搜索、预览与下载">
      <template #actions>
        <UiButton variant="ghost" :disabled="refreshing" @click="refresh">
          <RefreshCw :size="14" :class="{ spin: refreshing }" />
          {{ refreshing ? '同步中' : '同步' }}
        </UiButton>
      </template>
    </PageHeader>

    <EmptyState v-if="loading" :icon="LoaderCircle" busy title="正在读取资料索引" compact />
    <template v-else>
      <div v-if="overview" class="source-strip">
        <span class="source-name">{{ overview.sources.map((s) => s.name).join(' · ') }}</span>
        <span class="source-meta">
          {{ overview.files }} 个文件 · {{ overview.folders }} 个目录 ·
          {{ sizeText(overview.bytes) }}
        </span>
        <span class="source-synced" :class="{ stale: overview.stale }">{{ synced }}</span>
      </div>
      <p v-if="refreshError" class="inline-error" role="alert">
        <TriangleAlert :size="14" />
        {{ refreshError }}
      </p>

      <template v-if="selected">
        <UiButton variant="ghost" class="back-button" @click="selected = null">
          <ArrowLeft :size="15" />返回列表
        </UiButton>
        <article class="detail-card">
          <h2>{{ selected.name }}</h2>
          <dl class="detail-facts">
            <div>
              <dt>来源</dt>
              <dd>{{ selected.sourceName }}</dd>
            </div>
            <div>
              <dt>类型</dt>
              <dd>{{ selected.ext ? selected.ext.toUpperCase() : '未知' }}</dd>
            </div>
            <div>
              <dt>大小</dt>
              <dd>{{ sizeText(selected.size) }}</dd>
            </div>
            <div>
              <dt>描述</dt>
              <dd>{{ selected.description || '—' }}</dd>
            </div>
            <div>
              <dt>目录</dt>
              <dd>{{ selected.folder }}</dd>
            </div>
            <div>
              <dt>获取方式</dt>
              <dd>{{ selectedKind }}</dd>
            </div>
          </dl>
          <div class="detail-actions">
            <template v-if="selected.download.kind === 'direct'">
              <UiButton variant="primary" :disabled="fileBusy !== null" @click="download(selected)">
                <Download :size="14" />
                {{ fileBusy === 'download' ? '下载中' : '下载' }}
              </UiButton>
              <UiButton :disabled="fileBusy !== null" @click="preview(selected)">
                <Eye :size="14" />
                {{ fileBusy === 'preview' ? '打开中' : '预览' }}
              </UiButton>
            </template>
            <UiButton
              v-else-if="selected.download.kind === 'page'"
              variant="primary"
              :disabled="!selected.download.url"
              @click="openLanding(selected)"
            >
              <ExternalLink :size="14" />
              打开链接
            </UiButton>
          </div>
          <p v-if="fileError" class="inline-error" role="alert">
            <TriangleAlert :size="14" />
            {{ fileError }}
          </p>
          <p v-if="savedPath" class="saved-note" role="status">
            <Check :size="14" />
            已保存到 {{ savedPath }}
          </p>
          <p v-if="selected.download.note" class="detail-note">
            {{ selected.download.note }}
          </p>
          <p v-if="selectedSource?.note" class="detail-note quiet">
            {{ selectedSource.note }}
          </p>
        </article>
      </template>

      <template v-else>
        <div class="search-bar">
          <Search :size="15" />
          <input
            :value="query"
            type="search"
            placeholder="搜索文件名、目录或来源"
            :aria-label="'搜索资料'"
            @input="onQuery(($event.target as HTMLInputElement).value)"
          />
          <LoaderCircle v-if="searching" :size="14" class="spin" />
        </div>

        <div v-if="sources.length > 1" class="source-row">
          <button
            type="button"
            class="ext-pill"
            :class="{ active: activeSource === '' }"
            @click="pickSource('')"
          >
            全部来源<span>{{ overview?.files ?? 0 }}</span>
          </button>
          <button
            v-for="source in sources"
            :key="source.id"
            type="button"
            class="ext-pill"
            :class="{ active: activeSource === source.id }"
            @click="pickSource(source.id)"
          >
            {{ source.label }}<span>{{ source.count }}</span>
          </button>
        </div>

        <div v-if="hasIndex" class="ext-row">
          <button
            v-for="ext in exts"
            :key="ext.id"
            type="button"
            class="ext-pill"
            :class="{ active: activeExt === ext.id }"
            @click="pickExt(ext.id)"
          >
            {{ ext.label }}<span>{{ ext.count }}</span>
          </button>
        </div>

        <EmptyState
          v-if="!hasIndex"
          :icon="Database"
          title="还没有资料索引"
          description="点右上角「同步」从来源拉取最新清单；只需要几秒，且只下载清单本身。"
          compact
          class="library-state"
        />
        <EmptyState
          v-else-if="error"
          :icon="TriangleAlert"
          tone="danger"
          title="无法读取资料索引"
          :description="error"
          compact
          class="library-state"
        />
        <EmptyState
          v-else-if="!items.length && !searching"
          :icon="FileText"
          title="没有找到相关资料"
          description="换一个关键词，或切回「全部」类型。"
          compact
          class="library-state"
        />
        <ul v-else class="entry-list">
          <li v-for="entry in items" :key="entry.id">
            <button type="button" class="entry-row" @click="openEntry(entry)">
              <span class="entry-main">
                <span class="entry-name">{{ entry.name }}</span>
                <span class="entry-desc">
                  {{ entry.description || entry.folder }} · {{ entry.sourceName }}
                </span>
              </span>
              <span class="entry-side">
                <span class="entry-meta">
                  {{ entry.ext ? entry.ext.toUpperCase() : '未知' }} · {{ sizeText(entry.size) }}
                </span>
              </span>
            </button>
          </li>
        </ul>

        <UiButton
          v-if="items.length && items.length < total"
          variant="ghost"
          class="more-button"
          :disabled="searching"
          @click="loadMore"
        >
          再显示 {{ Math.min(PAGE, total - items.length) }} 条（共 {{ total }} 条）
        </UiButton>
        <p v-else-if="items.length" class="result-count">共 {{ total }} 条</p>
      </template>
    </template>
  </section>
</template>

<style scoped>
.library-page {
  padding-bottom: 8px;
}
.back-button {
  align-self: flex-start;
  margin-bottom: 10px;
}
.library-state {
  margin-top: 24px;
}
.spin {
  animation: spin 1s linear infinite;
}
@keyframes spin {
  to {
    transform: rotate(360deg);
  }
}

.source-strip {
  display: flex;
  align-items: baseline;
  gap: 10px;
  flex-wrap: wrap;
  margin: 4px 0 14px;
  color: var(--text-secondary);
  font-size: 12.5px;
}
.source-name {
  color: var(--text);
  font-weight: 600;
}
.source-meta {
  color: var(--text-secondary);
}
.source-synced {
  color: var(--text-tertiary);
}
.source-synced.stale {
  color: var(--warning, var(--text-secondary));
}

.inline-error {
  display: flex;
  align-items: center;
  gap: 6px;
  margin: 0 0 12px;
  padding: 9px 12px;
  border: 1px solid var(--border);
  border-radius: var(--radius);
  background: var(--surface-subtle);
  color: var(--danger);
  font-size: 12.5px;
}

.search-bar {
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 0 12px;
  height: 38px;
  border: 1px solid var(--border);
  border-radius: var(--radius-lg);
  background: var(--panel, var(--surface));
  color: var(--text-tertiary);
}
.search-bar input {
  flex: 1;
  min-width: 0;
  border: 0;
  background: transparent;
  color: var(--text);
  font-size: 13px;
  outline: none;
}

.source-row,
.ext-row {
  display: flex;
  flex-wrap: wrap;
  gap: 6px;
  margin: 12px 0 4px;
}
.ext-pill {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  padding: 4px 10px;
  border: 1px solid var(--border);
  border-radius: 999px;
  background: transparent;
  color: var(--text-secondary);
  font-size: 12px;
}
.ext-pill span {
  color: var(--text-tertiary);
  font-size: 11px;
}
.ext-pill.active {
  border-color: var(--accent);
  background: var(--accent-soft, var(--surface-subtle));
  color: var(--accent);
}

.entry-list {
  margin: 8px 0 0;
  padding: 0;
  list-style: none;
  border: 1px solid var(--border);
  border-radius: var(--radius-lg);
  overflow: hidden;
}
.entry-list li + li {
  border-top: 1px solid var(--divider, var(--border));
}
.entry-row {
  display: flex;
  align-items: center;
  gap: 14px;
  width: 100%;
  padding: 10px 14px;
  border: 0;
  background: transparent;
  color: inherit;
  text-align: left;
  cursor: pointer;
}
.entry-row:hover {
  background: var(--surface-hover);
}
.entry-main {
  flex: 1;
  min-width: 0;
  display: flex;
  flex-direction: column;
  gap: 2px;
}
.entry-name {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  font-size: 13px;
}
.entry-desc {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  color: var(--text-tertiary);
  font-size: 12px;
}
.entry-side {
  flex-shrink: 0;
  display: flex;
  align-items: center;
  gap: 10px;
}
.entry-meta {
  color: var(--text-tertiary);
  font-size: 12px;
  font-variant-numeric: tabular-nums;
}

.more-button {
  margin-top: 12px;
}
.result-count {
  margin: 10px 0 0;
  color: var(--text-tertiary);
  font-size: 12px;
}

.detail-card {
  padding: 18px 20px;
  border: 1px solid var(--border);
  border-radius: var(--radius-lg);
  background: var(--panel, var(--surface));
}
.detail-card h2 {
  margin: 0 0 14px;
  font-size: 16px;
  line-height: 1.5;
  word-break: break-word;
}
.detail-facts {
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(150px, 1fr));
  gap: 10px 18px;
  margin: 0 0 14px;
}
.detail-facts dt {
  color: var(--text-tertiary);
  font-size: 11.5px;
}
.detail-facts dd {
  margin: 2px 0 0;
  font-size: 13px;
  word-break: break-word;
}
.detail-actions {
  display: flex;
  flex-wrap: wrap;
  gap: 8px;
  margin: 0 0 14px;
}
.saved-note {
  display: flex;
  align-items: center;
  gap: 6px;
  margin: 0 0 10px;
  color: var(--success, var(--text-secondary));
  font-size: 12.5px;
  word-break: break-all;
}
.detail-note {
  margin: 0 0 8px;
  color: var(--text-secondary);
  font-size: 12.5px;
  line-height: 1.6;
}
.detail-note.quiet {
  color: var(--text-tertiary);
}
</style>
