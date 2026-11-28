<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue';
import {
  ArrowLeft,
  ExternalLink,
  LoaderCircle,
  MessageSquareText,
  Search,
  TriangleAlert,
  X,
} from 'lucide-vue-next';
import { bridge } from '../../shared/bridge';
import type { ForumMeta, ForumPost } from '../../types';
import PageHeader from '../../components/ui/PageHeader.vue';
import SegmentedTabs from '../../components/ui/SegmentedTabs.vue';
import EmptyState from '../../components/ui/EmptyState.vue';
import InlineAlert from '../../components/ui/InlineAlert.vue';
import UiButton from '../../components/ui/UiButton.vue';
import UiSwitch from '../../components/ui/UiSwitch.vue';
import { COMMUNITY_POST_SEMANTIC_KEY } from './community';

const emit = defineEmits<{ back: [] }>();

const PAGE_SIZE = 20;
const SORT_TABS = [
  { id: 'active', title: '最近活动' },
  { id: 'latest', title: '最新回复' },
  { id: 'hot', title: '最热' },
] as const;

const meta = ref<ForumMeta | null>(null);
const posts = ref<ForumPost[]>([]);
const total = ref(0);
const loading = ref(true);
const loadingMore = ref(false);
const error = ref('');

const query = ref('');
const category = ref('all');
const tag = ref('');
const sort = ref<'active' | 'latest' | 'hot'>('active');
const semantic = ref(false);
/** 服务端在 semantic 请求里回填的 mode；`keyword` 表示发生了回退。 */
const responseMode = ref<'semantic' | 'keyword' | ''>('');

const semanticFallback = computed(
  () => semantic.value && !!query.value.trim() && responseMode.value === 'keyword',
);

let searchTimer = 0;
let requestId = 0;

const categoryTabs = computed(() => [
  { id: 'all', title: '全部' },
  ...(meta.value?.categories ?? []).map((item) => ({ id: item.slug, title: item.name })),
]);
const tagChips = computed(() => (meta.value?.tags ?? []).slice(0, 12));

/** 来源枚举 → 展示名；未知来源不显示徽标。 */
function sourceLabel(code: string | undefined): string {
  switch (code) {
    case 'xjtu_app':
      return '交大门';
    default:
      return '';
  }
}

/** 数据来源：名称由服务端提供，缺失时回落到站点域名。 */
const sourceName = computed(() => meta.value?.source?.name?.trim() || '交大门');
const sourceSite = computed(() => meta.value?.source?.site || 'xjtu.app');
const sourceUrl = computed(() => meta.value?.source?.url || 'https://xjtu.app/');
const syncedAt = ref('');
let metaRequestId = 0;

function errorText(reason: unknown, fallback: string): string {
  if (typeof reason === 'string' && reason.trim()) return reason;
  if (reason instanceof Error && reason.message) return reason.message;
  return fallback;
}

function displaySummary(post: ForumPost): string {
  const summary = post.summary?.trim();
  if (summary) return summary;
  return post.excerpt?.trim() ?? '';
}

function formatDate(value: string | null): string {
  if (!value) return '';
  const date = new Date(value);
  if (Number.isNaN(date.getTime())) return value.slice(0, 10);
  const month = `${date.getMonth() + 1}`.padStart(2, '0');
  const day = `${date.getDate()}`.padStart(2, '0');
  return `${date.getFullYear()}-${month}-${day}`;
}

function formatSynced(value: string | null): string {
  if (!value) return '';
  const date = new Date(value);
  if (Number.isNaN(date.getTime())) return value;
  const month = `${date.getMonth() + 1}`.padStart(2, '0');
  const day = `${date.getDate()}`.padStart(2, '0');
  const hours = `${date.getHours()}`.padStart(2, '0');
  const minutes = `${date.getMinutes()}`.padStart(2, '0');
  return `${date.getFullYear()}-${month}-${day} ${hours}:${minutes}`;
}

/**
 * Loads global categories plus tags scoped to `scope` (empty = all). When the
 * selected tag no longer exists under the new scope — or the bar would be
 * hidden because there are fewer than two tags — it clears the tag and returns
 * true so the caller can skip its own list reload: the tag watcher handles it.
 */
async function loadMeta(scope: string): Promise<boolean> {
  const current = ++metaRequestId;
  try {
    const value = await bridge.forumMeta(scope || undefined);
    if (current !== metaRequestId) return false;
    meta.value = value;
    syncedAt.value = formatSynced(value.syncedAt);
    const visible = value.tags.length > 1;
    if (tag.value && (!visible || !value.tags.some((item) => item.tag === tag.value))) {
      tag.value = '';
      return true;
    }
  } catch {
    // 元数据失败不影响列表；分类与标签隐藏即可。
  }
  return false;
}

async function load(reset: boolean) {
  const current = ++requestId;
  if (reset) {
    loading.value = true;
    error.value = '';
  } else {
    loadingMore.value = true;
  }
  try {
    const page = await bridge.forumPosts({
      category: category.value === 'all' ? undefined : category.value,
      tag: tag.value || undefined,
      q: query.value.trim() || undefined,
      sort: sort.value,
      mode: semantic.value ? 'semantic' : undefined,
      limit: PAGE_SIZE,
      offset: reset ? 0 : posts.value.length,
    });
    if (current !== requestId) return;
    posts.value = reset ? page.items : [...posts.value, ...page.items];
    total.value = page.total;
    responseMode.value = page.mode ?? '';
  } catch (reason) {
    if (current === requestId) error.value = errorText(reason, '无法读取帖子中心');
  } finally {
    if (current === requestId) {
      loading.value = false;
      loadingMore.value = false;
    }
  }
}

function openPost(post: ForumPost) {
  void bridge.openUrl(post.url);
}

function clearQuery() {
  query.value = '';
}

function selectTag(value: string) {
  tag.value = tag.value === value ? '' : value;
}

function readSemanticPreference() {
  try {
    semantic.value = localStorage.getItem(COMMUNITY_POST_SEMANTIC_KEY) === '1';
  } catch {
    semantic.value = false;
  }
}

function toggleSemantic() {
  semantic.value = !semantic.value;
  try {
    localStorage.setItem(COMMUNITY_POST_SEMANTIC_KEY, semantic.value ? '1' : '0');
  } catch {
    // 智能搜索只是本机偏好；存储不可用不影响当前页面。
  }
}

watch(query, () => {
  window.clearTimeout(searchTimer);
  searchTimer = window.setTimeout(() => void load(true), 350);
});
// 分类切换先刷新该分类下的标签；若标签被清空，由 tag watcher 触发列表。
watch(category, async () => {
  const cleared = await loadMeta(category.value === 'all' ? '' : category.value);
  if (!cleared) void load(true);
});
watch([tag, sort], () => void load(true));
// 开关只影响有关键词的检索；空关键词时服务端本来就走普通列表。
watch(semantic, () => {
  if (query.value.trim()) void load(true);
});

onMounted(() => {
  readSemanticPreference();
  void loadMeta(category.value === 'all' ? '' : category.value);
  void load(true);
});
onBeforeUnmount(() => window.clearTimeout(searchTimer));
</script>

<template>
  <section class="desktop-page community-page post-page">
    <UiButton variant="ghost" class="back-button" @click="emit('back')">
      <ArrowLeft :size="15" />返回社区广场
    </UiButton>
    <PageHeader title="帖子中心" description="西交论坛的经验帖与讨论，摘要与全文链接" />

    <section class="post-block">
      <div class="section-search-row">
        <div class="section-search-wrap">
          <Search :size="14" class="section-search-icon" aria-hidden="true" />
          <input
            v-model="query"
            type="text"
            class="section-search"
            placeholder="搜索标题、摘要或作者…"
            aria-label="搜索帖子中心"
            autocomplete="off"
            spellcheck="false"
          />
          <button
            v-if="query"
            type="button"
            class="section-search-clear"
            aria-label="清除"
            @click="clearQuery"
          >
            <X :size="13" />
          </button>
        </div>
        <div class="post-semantic-toggle">
          <UiSwitch :checked="semantic" label="智能搜索" @toggle="toggleSemantic" />
          <span>智能搜索</span>
        </div>
      </div>

      <InlineAlert v-if="semanticFallback" tone="info" title="语义搜索暂不可用">
        已按关键词搜索。
      </InlineAlert>

      <SegmentedTabs
        v-if="categoryTabs.length > 1"
        v-model="category"
        :tabs="categoryTabs"
        label="帖子分类"
        compact
        class="post-category-tabs"
      />

      <div class="post-filter-row">
        <div v-if="tagChips.length > 1" class="section-tags" role="group" aria-label="标签筛选">
          <button type="button" class="section-tag" :class="{ active: !tag }" @click="tag = ''">
            全部
          </button>
          <button
            v-for="item in tagChips"
            :key="item.tag"
            type="button"
            class="section-tag"
            :class="{ active: tag === item.tag }"
            @click="selectTag(item.tag)"
          >
            #{{ item.tag }}
          </button>
        </div>
        <SegmentedTabs v-model="sort" :tabs="SORT_TABS" label="排序" compact class="post-sort" />
      </div>

      <EmptyState
        v-if="loading"
        :icon="LoaderCircle"
        busy
        title="正在读取帖子"
        compact
        class="section-state"
      />
      <EmptyState
        v-else-if="error"
        :icon="TriangleAlert"
        tone="danger"
        title="无法读取帖子中心"
        :description="error"
        compact
        class="section-state"
      >
        <UiButton variant="ghost" @click="load(true)">重试</UiButton>
      </EmptyState>
      <EmptyState
        v-else-if="!posts.length"
        :icon="MessageSquareText"
        title="没有找到帖子"
        description="换个关键词或清除标签筛选试试。"
        compact
        class="section-state"
      />

      <template v-else>
        <p class="post-count">
          共 {{ total }} 条<span v-if="syncedAt"> · 数据更新于 {{ syncedAt }}</span>
        </p>
        <div class="section-list">
          <button
            v-for="post in posts"
            :key="post.id"
            type="button"
            class="section-item"
            @click="openPost(post)"
          >
            <span class="section-item-thumb is-placeholder post-thumb">
              <MessageSquareText :size="17" :stroke-width="1.7" />
            </span>
            <span class="section-item-body">
              <span class="section-item-course-code">{{ post.category.name }}</span>
              <strong class="section-item-title">{{ post.title }}</strong>
              <span v-if="displaySummary(post)" class="section-item-summary">{{
                displaySummary(post)
              }}</span>
              <span class="section-item-meta">
                <span v-if="post.tags.length" class="section-item-tags">
                  <span
                    v-for="item in post.tags.slice(0, 3)"
                    :key="item"
                    class="section-item-tag"
                    >{{ item }}</span
                  >
                </span>
                <span v-if="post.summaryKind === 1" class="section-item-badge is-ai">AI 摘要</span>
                <span v-else-if="post.excerptKind === 0" class="section-item-badge">仅链接</span>
                <span v-if="sourceLabel(post.sourceCode)" class="section-item-badge is-source">
                  {{ sourceLabel(post.sourceCode) }}
                </span>
                <span class="section-item-date">
                  {{ post.author ? `${post.author} · ` : '' }}{{ formatDate(post.lastActivityAt) }}
                </span>
                <ExternalLink :size="12" class="post-open-icon" aria-hidden="true" />
              </span>
            </span>
          </button>
        </div>

        <div v-if="posts.length < total" class="post-more">
          <UiButton variant="ghost" :disabled="loadingMore" @click="load(false)">
            <LoaderCircle v-if="loadingMore" :size="14" class="spinning" />
            {{ loadingMore ? '正在加载' : `加载更多（${posts.length}/${total}）` }}
          </UiButton>
        </div>

        <p class="post-source">
          内容来自{{ sourceName }}（{{ sourceSite }}），仅展示标题、摘要与回链；全文与版权归原作者。
          <button type="button" class="post-source-link" @click="bridge.openUrl(sourceUrl)">
            前往{{ sourceName }}
          </button>
        </p>
      </template>
    </section>
  </section>
</template>

<style scoped>
.post-page {
  padding-bottom: 8px;
}
.post-block {
  margin-top: 4px;
}

.post-page .post-category-tabs {
  margin-bottom: 12px;
}

.post-filter-row {
  display: flex;
  flex-wrap: wrap;
  /* Keep the sort control on the first tag line even when chips wrap. */
  align-items: flex-start;
  justify-content: space-between;
  gap: 10px 18px;
  margin-bottom: 10px;
}
.post-filter-row .section-tags {
  margin-bottom: 0;
}
.post-sort {
  align-self: flex-start;
  margin-left: auto;
  margin-bottom: 0;
}

.post-count {
  margin: 0 0 8px;
  color: var(--text-tertiary);
  font-size: 12px;
}

.post-thumb {
  background: var(--surface-subtle);
  color: var(--text-tertiary);
}

.post-open-icon {
  color: var(--text-tertiary);
}

.section-item-badge.is-ai {
  background: color-mix(in srgb, var(--accent) 12%, transparent);
  color: var(--accent);
}

.post-more {
  display: flex;
  justify-content: center;
  padding: 18px 0 6px;
}

.post-origin {
  display: inline-flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 2px;
}
.section-item-badge.is-source {
  color: var(--text-tertiary);
  border-color: var(--border);
}
.post-source {
  margin: 14px 0 0;
  padding-top: 12px;
  border-top: 1px solid var(--border);
  color: var(--text-tertiary);
  font-size: 11.5px;
  line-height: 1.6;
}
.post-source-link {
  border: 0;
  padding: 0;
  background: transparent;
  color: var(--accent);
  font-size: 11.5px;
}
.post-source-link:hover {
  text-decoration: underline;
}

/* ── 以下搜索与列表样式与 CommunitySectionView 的有意保持一致 ── */
.section-search-row {
  display: flex;
  align-items: center;
  gap: 12px;
  margin-bottom: 14px;
}
.section-search-wrap {
  position: relative;
  display: flex;
  flex: 1;
  min-width: 0;
  align-items: center;
}
.post-semantic-toggle {
  display: flex;
  flex-shrink: 0;
  align-items: center;
  gap: 8px;
  color: var(--text-secondary);
  font-size: 12.5px;
  white-space: nowrap;
}
.section-search-icon {
  position: absolute;
  left: 12px;
  color: var(--text-tertiary);
  pointer-events: none;
}
.section-search {
  width: 100%;
  height: 36px;
  padding: 0 36px;
  border: 1px solid var(--control-border);
  border-radius: var(--radius-lg);
  background: var(--control-bg);
  color: var(--text);
  font-size: 13px;
  transition:
    border-color var(--duration-fast) ease,
    box-shadow var(--duration-fast) ease;
}
.section-search:focus {
  outline: none;
  border-color: var(--accent);
  box-shadow: var(--focus-ring);
}
.section-search::placeholder {
  color: var(--text-tertiary);
}
.section-search-clear {
  position: absolute;
  right: 10px;
  display: grid;
  place-items: center;
  width: 22px;
  height: 22px;
  border: 0;
  border-radius: var(--radius-sm);
  background: transparent;
  color: var(--text-tertiary);
}
.section-search-clear:hover {
  background: var(--surface-hover);
  color: var(--text);
}

.section-tags {
  display: flex;
  flex-wrap: wrap;
  gap: 7px;
  margin-bottom: 16px;
}
.section-tag {
  padding: 4px 11px;
  border: 1px solid var(--border);
  border-radius: var(--radius-full);
  background: transparent;
  color: var(--text-secondary);
  font-size: 12px;
  transition:
    border-color var(--duration-fast) ease,
    background var(--duration-fast) ease,
    color var(--duration-fast) ease;
}
.section-tag:hover {
  border-color: var(--border-strong);
  color: var(--text);
}
.section-tag.active {
  border-color: var(--accent);
  background: color-mix(in srgb, var(--accent) 10%, transparent);
  color: var(--accent);
  font-weight: 500;
}

.section-state {
  margin: 8px 0 0;
}

.section-list {
  display: flex;
  flex-direction: column;
  gap: 2px;
}
.section-item {
  display: flex;
  align-items: flex-start;
  gap: 14px;
  width: 100%;
  padding: 13px 14px;
  border: 0;
  border-radius: var(--radius-lg);
  background: transparent;
  color: var(--text);
  text-align: left;
  transition: background var(--duration-fast) ease;
}
.section-item:hover,
.section-item:focus-visible {
  background: var(--surface-hover);
}
.section-item:focus-visible {
  outline: 2px solid var(--accent);
  outline-offset: -2px;
}
.section-item-thumb {
  flex-shrink: 0;
  width: 52px;
  height: 52px;
  overflow: hidden;
  border-radius: var(--radius);
}
.section-item-thumb.is-placeholder {
  display: grid;
  place-items: center;
}
.section-item-body {
  display: flex;
  flex-direction: column;
  gap: 3px;
  min-width: 0;
  flex: 1;
}
.section-item-course-code {
  color: var(--accent);
  font-size: 11.5px;
  font-weight: 600;
  letter-spacing: 0.03em;
  font-variant-numeric: tabular-nums;
}
.section-item-title {
  font-size: 14px;
  font-weight: 600;
  line-height: 1.35;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.section-item-summary {
  color: var(--text-secondary);
  font-size: 12.5px;
  line-height: 1.5;
  overflow: hidden;
  display: -webkit-box;
  -webkit-line-clamp: 2;
  -webkit-box-orient: vertical;
}
.section-item-meta {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 6px;
  margin-top: 4px;
}
.section-item-tags {
  display: flex;
  flex-wrap: wrap;
  gap: 5px;
}
.section-item-tag {
  padding: 1px 7px;
  border-radius: var(--radius-full);
  background: var(--surface-subtle);
  color: var(--text-tertiary);
  font-size: 11px;
}
.section-item-badge {
  padding: 1px 7px;
  border-radius: var(--radius-full);
  background: var(--surface-subtle);
  color: var(--text-tertiary);
  font-size: 11px;
  font-weight: 500;
}
.section-item-date {
  color: var(--text-tertiary);
  font-size: 11.5px;
  font-variant-numeric: tabular-nums;
}

@media (max-width: 760px) {
  .post-filter-row {
    flex-direction: column;
    align-items: stretch;
  }
  .post-sort {
    margin-left: 0;
  }
}
</style>
