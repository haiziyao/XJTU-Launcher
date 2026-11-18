<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from 'vue';
import {
  ArrowLeft,
  Clock,
  ExternalLink,
  LoaderCircle,
  Search,
  Tag,
  TriangleAlert,
  X,
} from 'lucide-vue-next';
import { bridge } from '../../shared/bridge';
import { renderCommunityMarkdown } from '../../shared/markdown';
import { searchItems, sortItems, staleness } from './community';
import type { CommunitySection } from './community';
import type { PackItem } from '../../types';
import EmptyState from '../../components/ui/EmptyState.vue';
import PageHeader from '../../components/ui/PageHeader.vue';
import UiButton from '../../components/ui/UiButton.vue';

const props = defineProps<{ section: CommunitySection }>();
const emit = defineEmits<{ back: [] }>();

type View = 'list' | 'detail';

const view = ref<View>('list');
const activeItem = ref<PackItem | null>(null);

const items = ref<PackItem[]>([]);
const loading = ref(true);
const error = ref('');
const warning = ref('');

const query = ref('');
const activeTag = ref('');
const listScroll = ref(0);

const listRef = ref<HTMLElement | null>(null);
const searchRef = ref<HTMLInputElement | null>(null);

function onKeydown(e: KeyboardEvent) {
  if (e.key === 'Escape') {
    if (view.value === 'detail') {
      goBack();
    } else {
      emit('back');
    }
  }
}

onMounted(() => {
  window.addEventListener('keydown', onKeydown);
  void loadItems();
});
onBeforeUnmount(() => window.removeEventListener('keydown', onKeydown));

watch(
  () => props.section.id,
  () => {
    view.value = 'list';
    activeItem.value = null;
    items.value = [];
    loading.value = true;
    error.value = '';
    warning.value = '';
    query.value = '';
    activeTag.value = '';
    void loadItems();
  },
);

async function loadItems() {
  loading.value = true;
  error.value = '';
  try {
    const response = await bridge.communityPack();
    if (response.warning) warning.value = response.warning;
    items.value = response.pack.items.filter((item) => item.section === props.section.id);
  } catch (err) {
    error.value = err instanceof Error ? err.message : String(err);
  } finally {
    loading.value = false;
  }
}

/** All tags that appear in this section's items. */
const allTags = computed(() => {
  const seen = new Set<string>();
  for (const item of items.value) {
    for (const tag of item.tags) seen.add(tag);
  }
  return Array.from(seen);
});

const displayItems = computed(() => {
  let list = sortItems(items.value);
  // Expired items go last.
  const fresh = list.filter((item) => staleness(item) !== 'expired');
  const expired = list.filter((item) => staleness(item) === 'expired');
  list = [...fresh, ...expired];
  if (activeTag.value) list = list.filter((item) => item.tags.includes(activeTag.value));
  if (query.value.trim()) list = searchItems(list, query.value);
  return list;
});

function openItem(item: PackItem) {
  listScroll.value = listRef.value?.scrollTop ?? 0;
  activeItem.value = item;
  view.value = 'detail';
}

function goBack() {
  view.value = 'list';
  activeItem.value = null;
  void nextTick(() => {
    if (listRef.value) listRef.value.scrollTop = listScroll.value;
  });
}

function clearQuery() {
  query.value = '';
  void nextTick(() => searchRef.value?.focus());
}

function openLink(url: string) {
  void bridge.openUrl(url);
}

function hostOf(url: string): string {
  try {
    return new URL(url).host;
  } catch {
    return url;
  }
}

const detailHtml = computed(() => {
  if (!activeItem.value?.body) return '';
  return renderCommunityMarkdown(activeItem.value.body);
});

const detailStaleness = computed(() => {
  if (!activeItem.value) return 'fresh';
  return staleness(activeItem.value);
});

function friendlyDate(value: string): string {
  const match = /^(\d{4})-(\d{2})-(\d{2})$/.exec(value.trim());
  if (!match) return value;
  return `${match[1]} 年 ${Number(match[2])} 月 ${Number(match[3])} 日`;
}

function permissionLabel(p: string): string {
  if (p === 'original') return '原创';
  if (p === 'authorized') return '已获授权';
  if (p === 'official-public') return '官方公开';
  if (p === 'link-only') return '链接引用';
  return p;
}
</script>

<template>
  <!-- DETAIL VIEW -->
  <section v-if="view === 'detail' && activeItem" class="desktop-page section-page">
    <UiButton variant="ghost" class="back-button" @click="goBack">
      <ArrowLeft :size="15" />返回{{ section.title }}
    </UiButton>

    <article class="detail">
      <!-- cover -->
      <div v-if="activeItem.cover" class="detail-cover">
        <img
          :src="activeItem.cover"
          :alt="activeItem.coverCredit ?? activeItem.title"
          loading="lazy"
          decoding="async"
        />
        <p v-if="activeItem.coverCredit" class="detail-cover-credit">
          {{ activeItem.coverCredit }}
        </p>
      </div>
      <div v-else class="detail-cover-placeholder" :style="{ background: section.accentSoft }">
        <component
          :is="section.icon"
          :size="36"
          :stroke-width="1.4"
          :style="{ color: section.accent }"
        />
      </div>

      <!-- title + meta -->
      <div class="detail-head">
        <div v-if="activeItem.tags.length" class="detail-tags">
          <span v-for="tag in activeItem.tags" :key="tag" class="detail-tag">{{ tag }}</span>
        </div>
        <h1 class="detail-title">{{ activeItem.title }}</h1>
        <p v-if="activeItem.course" class="detail-course-code">{{ activeItem.course.code }}</p>
        <p class="detail-summary">{{ activeItem.summary }}</p>
      </div>

      <!-- staleness notice -->
      <div v-if="detailStaleness === 'expired'" class="detail-notice is-expired" role="alert">
        <TriangleAlert :size="14" />已过期——内容可能不再适用，请以官方渠道为准。
      </div>
      <div v-else-if="detailStaleness === 'stale'" class="detail-notice is-stale" role="status">
        <Clock :size="14" />信息可能已过期，请核实后参考。
      </div>

      <!-- course facts -->
      <dl v-if="activeItem.course" class="detail-course-card">
        <div v-if="activeItem.course.name">
          <dt>课程名称</dt>
          <dd>{{ activeItem.course.name }}</dd>
        </div>
        <div v-if="activeItem.course.credits != null">
          <dt>学分</dt>
          <dd>{{ activeItem.course.credits }}</dd>
        </div>
        <div v-if="activeItem.course.semester">
          <dt>学期</dt>
          <dd>{{ activeItem.course.semester }}</dd>
        </div>
      </dl>

      <!-- fact cards -->
      <dl v-if="activeItem.facts.length" class="detail-facts">
        <div v-for="fact in activeItem.facts" :key="fact.label" class="detail-fact">
          <dt>{{ fact.label }}</dt>
          <dd>{{ fact.value }}</dd>
        </div>
      </dl>

      <!-- body -->
      <div v-if="detailHtml" class="detail-body prose" v-html="detailHtml" />
      <p v-else-if="!activeItem.body" class="detail-no-body">（该条目没有正文）</p>

      <!-- related links -->
      <section v-if="activeItem.links.length" class="detail-links">
        <h2 class="detail-section-title">相关链接</h2>
        <ul class="detail-link-list">
          <li v-for="link in activeItem.links" :key="link.url">
            <button type="button" class="detail-link" @click="openLink(link.url)">
              <span class="detail-link-title">{{ link.title }}</span>
              <span v-if="link.description" class="detail-link-desc">{{ link.description }}</span>
              <span class="detail-link-host">{{ hostOf(link.url) }}</span>
              <ExternalLink :size="12" class="detail-link-icon" aria-hidden="true" />
            </button>
          </li>
        </ul>
      </section>

      <!-- source & dates -->
      <footer class="detail-footer">
        <div class="detail-source">
          <Tag :size="12" aria-hidden="true" />
          来源：
          <button type="button" class="detail-source-link" @click="openLink(activeItem.source.url)">
            {{ activeItem.source.name }}
          </button>
          <span class="detail-source-permission">{{
            permissionLabel(activeItem.source.permission)
          }}</span>
        </div>
        <div class="detail-dates">
          <span v-if="activeItem.publishedAt"
            >发布于 {{ friendlyDate(activeItem.publishedAt) }}</span
          >
          <span>更新于 {{ friendlyDate(activeItem.updatedAt) }}</span>
          <span v-if="activeItem.validUntil">有效至 {{ friendlyDate(activeItem.validUntil) }}</span>
        </div>
      </footer>
    </article>
  </section>

  <!-- LIST VIEW -->
  <section v-else class="desktop-page section-page">
    <UiButton variant="ghost" class="back-button" @click="emit('back')">
      <ArrowLeft :size="15" />返回社区广场
    </UiButton>
    <PageHeader :title="section.title" :description="section.description" />

    <!-- warning (user pack fallback) -->
    <div v-if="warning" class="section-warning" role="status">
      <TriangleAlert :size="13" />{{ warning }}
    </div>

    <!-- loading / error states -->
    <EmptyState
      v-if="loading"
      :icon="LoaderCircle"
      busy
      title="正在读取内容"
      compact
      class="section-state"
    />
    <EmptyState
      v-else-if="error"
      :icon="TriangleAlert"
      tone="danger"
      title="无法读取内容"
      :description="error"
      compact
      class="section-state"
    />

    <template v-else>
      <!-- search bar -->
      <div class="section-search-row">
        <div class="section-search-wrap">
          <Search :size="14" class="section-search-icon" aria-hidden="true" />
          <input
            ref="searchRef"
            v-model="query"
            type="text"
            class="section-search"
            :placeholder="`搜索${section.title}…`"
            :aria-label="`搜索${section.title}`"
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
      </div>

      <!-- tag filter -->
      <div v-if="allTags.length" class="section-tags" role="group" aria-label="标签筛选">
        <button
          type="button"
          class="section-tag"
          :class="{ active: !activeTag }"
          @click="activeTag = ''"
        >
          全部
        </button>
        <button
          v-for="tag in allTags"
          :key="tag"
          type="button"
          class="section-tag"
          :class="{ active: activeTag === tag }"
          @click="activeTag = activeTag === tag ? '' : tag"
        >
          {{ tag }}
        </button>
      </div>

      <!-- empty content -->
      <EmptyState
        v-if="!items.length"
        :icon="section.icon"
        :title="`${section.title}板块暂无内容`"
        description="首批内容整理完成后会出现在这里。"
        compact
        class="section-state"
      />

      <!-- no-match -->
      <EmptyState
        v-else-if="!displayItems.length"
        :icon="Search"
        title="没有找到相关内容"
        description="换个关键词或清除标签筛选试试。"
        compact
        class="section-state"
      />

      <!-- list -->
      <div v-else ref="listRef" class="section-list">
        <button
          v-for="item in displayItems"
          :key="item.id"
          type="button"
          class="section-item"
          :class="{ 'is-expired': staleness(item) === 'expired' }"
          @click="openItem(item)"
        >
          <!-- cover thumbnail -->
          <span v-if="item.cover" class="section-item-thumb">
            <img :src="item.cover" alt="" loading="lazy" decoding="async" />
          </span>
          <span
            v-else
            class="section-item-thumb is-placeholder"
            :style="{ background: section.accentSoft }"
          >
            <component
              :is="section.icon"
              :size="17"
              :stroke-width="1.7"
              :style="{ color: section.accent }"
            />
          </span>

          <span class="section-item-body">
            <!-- course code precedes title -->
            <span v-if="item.course" class="section-item-course-code">{{ item.course.code }}</span>
            <strong class="section-item-title">{{ item.title }}</strong>
            <span class="section-item-summary">{{ item.summary }}</span>
            <span class="section-item-meta">
              <span v-if="item.tags.length" class="section-item-tags">
                <span v-for="tag in item.tags.slice(0, 3)" :key="tag" class="section-item-tag">{{
                  tag
                }}</span>
              </span>
              <span v-if="staleness(item) === 'expired'" class="section-item-badge is-expired"
                >已过期</span
              >
              <span v-else-if="staleness(item) === 'stale'" class="section-item-badge is-stale"
                >可能过期</span
              >
              <span class="section-item-date">{{ item.updatedAt }}</span>
            </span>
          </span>
        </button>
      </div>
    </template>
  </section>
</template>

<style scoped>
.section-page {
  padding-bottom: 8px;
}

.section-state {
  margin-top: 32px;
}

.section-warning {
  display: flex;
  align-items: center;
  gap: 7px;
  margin-bottom: 14px;
  padding: 9px 13px;
  border: 1px solid var(--warning-border, #d97706);
  border-radius: var(--radius);
  color: var(--warning, #92400e);
  font-size: 12.5px;
}

/* ── Search bar ─────────────────────────────────────── */
.section-search-row {
  margin-bottom: 14px;
}
.section-search-wrap {
  position: relative;
  display: flex;
  align-items: center;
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
  padding: 0 36px 0 36px;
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
  transition:
    color var(--duration-fast) ease,
    background var(--duration-fast) ease;
}
.section-search-clear:hover {
  background: var(--surface-hover);
  color: var(--text);
}

/* ── Tag filter ──────────────────────────────────────── */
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

/* ── Item list ───────────────────────────────────────── */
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
.section-item.is-expired {
  opacity: 0.6;
}

.section-item-thumb {
  flex-shrink: 0;
  width: 52px;
  height: 52px;
  overflow: hidden;
  border-radius: var(--radius);
}
.section-item-thumb img {
  display: block;
  width: 100%;
  height: 100%;
  object-fit: cover;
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
  font-size: 11px;
  font-weight: 500;
}
.section-item-badge.is-expired {
  background: color-mix(in srgb, var(--danger) 12%, transparent);
  color: var(--danger);
}
.section-item-badge.is-stale {
  background: color-mix(in srgb, var(--warning, #d97706) 12%, transparent);
  color: var(--warning, #92400e);
}
.section-item-date {
  color: var(--text-tertiary);
  font-size: 11.5px;
  font-variant-numeric: tabular-nums;
}

/* ── Detail view ─────────────────────────────────────── */
.detail {
  max-width: 760px;
}

.detail-cover {
  position: relative;
  height: 220px;
  margin-bottom: 24px;
  overflow: hidden;
  border-radius: var(--radius-lg);
}
.detail-cover img {
  display: block;
  width: 100%;
  height: 100%;
  object-fit: cover;
}
.detail-cover-credit {
  position: absolute;
  right: 10px;
  bottom: 8px;
  padding: 2px 8px;
  border-radius: var(--radius-sm);
  background: rgba(0, 0, 0, 0.45);
  color: rgba(255, 255, 255, 0.85);
  font-size: 11px;
}
.detail-cover-placeholder {
  display: grid;
  place-items: center;
  height: 120px;
  margin-bottom: 24px;
  border-radius: var(--radius-lg);
}

.detail-head {
  margin-bottom: 20px;
}
.detail-tags {
  display: flex;
  flex-wrap: wrap;
  gap: 6px;
  margin-bottom: 10px;
}
.detail-tag {
  padding: 2px 9px;
  border-radius: var(--radius-full);
  background: var(--surface-subtle);
  color: var(--text-secondary);
  font-size: 12px;
}
.detail-title {
  margin: 0 0 6px;
  font-size: 22px;
  font-weight: 700;
  letter-spacing: -0.015em;
  line-height: 1.25;
}
.detail-course-code {
  margin: 0 0 6px;
  color: var(--accent);
  font-size: 13px;
  font-weight: 600;
  letter-spacing: 0.03em;
}
.detail-summary {
  margin: 0;
  color: var(--text-secondary);
  font-size: 14px;
  line-height: 1.6;
}

.detail-notice {
  display: flex;
  align-items: center;
  gap: 7px;
  margin-bottom: 18px;
  padding: 10px 14px;
  border-radius: var(--radius);
  font-size: 13px;
}
.detail-notice.is-expired {
  border: 1px solid color-mix(in srgb, var(--danger) 30%, transparent);
  background: color-mix(in srgb, var(--danger) 8%, transparent);
  color: var(--danger);
}
.detail-notice.is-stale {
  border: 1px solid color-mix(in srgb, var(--warning, #d97706) 30%, transparent);
  background: color-mix(in srgb, var(--warning, #d97706) 8%, transparent);
  color: var(--warning, #92400e);
}

.detail-course-card {
  display: flex;
  flex-wrap: wrap;
  gap: 0;
  margin: 0 0 20px;
  padding: 14px 18px;
  border: 1px solid var(--border);
  border-radius: var(--radius-lg);
  background: var(--panel, var(--surface));
}
.detail-course-card div {
  display: flex;
  flex-direction: column;
  gap: 2px;
  min-width: 140px;
  flex: 1;
  padding: 8px 10px;
}
.detail-course-card dt {
  color: var(--text-tertiary);
  font-size: 11px;
  font-weight: 600;
  letter-spacing: 0.04em;
  text-transform: uppercase;
}
.detail-course-card dd {
  margin: 0;
  font-size: 14px;
  font-weight: 500;
}

.detail-facts {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(160px, 1fr));
  gap: 10px;
  margin: 0 0 20px;
}
.detail-fact {
  padding: 12px 14px;
  border: 1px solid var(--border);
  border-radius: var(--radius);
  background: var(--panel, var(--surface));
}
.detail-fact dt {
  margin-bottom: 4px;
  color: var(--text-tertiary);
  font-size: 11px;
  font-weight: 600;
  letter-spacing: 0.04em;
}
.detail-fact dd {
  margin: 0;
  font-size: 13.5px;
  font-weight: 500;
}

/* prose: body Markdown */
.prose {
  margin-bottom: 24px;
  font-size: 14px;
  line-height: 1.75;
  color: var(--text);
  overflow-wrap: anywhere;
}
.prose :deep(h1),
.prose :deep(h2),
.prose :deep(h3) {
  margin: 1.4em 0 0.5em;
  font-weight: 600;
  letter-spacing: -0.01em;
  line-height: 1.3;
}
.prose :deep(h1) {
  font-size: 20px;
}
.prose :deep(h2) {
  font-size: 17px;
}
.prose :deep(h3) {
  font-size: 15px;
}
.prose :deep(p) {
  margin: 0 0 1em;
}
.prose :deep(ul),
.prose :deep(ol) {
  margin: 0 0 1em;
  padding-left: 1.5em;
}
.prose :deep(li) {
  margin-bottom: 0.3em;
}
.prose :deep(blockquote) {
  margin: 0 0 1em;
  padding-left: 1em;
  border-left: 3px solid var(--border-strong);
  color: var(--text-secondary);
}
.prose :deep(code) {
  padding: 1px 5px;
  border-radius: 4px;
  background: var(--surface-subtle);
  font-size: 0.88em;
}
.prose :deep(pre) {
  margin: 0 0 1em;
  padding: 14px 16px;
  overflow-x: auto;
  border-radius: var(--radius);
  background: var(--surface-subtle);
}
.prose :deep(pre code) {
  padding: 0;
  background: none;
}
.prose :deep(a) {
  color: var(--accent);
  text-decoration: underline;
  text-decoration-thickness: 1px;
  text-underline-offset: 2px;
}
.prose :deep(img) {
  max-width: 100%;
  border-radius: var(--radius);
  margin: 1em 0;
}
.prose :deep(hr) {
  margin: 1.6em 0;
  border: 0;
  border-top: 1px solid var(--divider);
}
.detail-no-body {
  color: var(--text-tertiary);
  font-size: 13px;
  font-style: italic;
  margin-bottom: 20px;
}

.detail-links {
  margin-bottom: 24px;
}
.detail-section-title {
  margin: 0 0 12px;
  color: var(--text-tertiary);
  font-size: 12px;
  font-weight: 600;
  letter-spacing: 0.04em;
  text-transform: uppercase;
}
.detail-link-list {
  display: flex;
  flex-direction: column;
  gap: 8px;
  margin: 0;
  padding: 0;
  list-style: none;
}
.detail-link {
  display: flex;
  flex-direction: column;
  align-items: flex-start;
  gap: 2px;
  width: 100%;
  padding: 12px 14px;
  border: 1px solid var(--border);
  border-radius: var(--radius-lg);
  background: var(--panel, var(--surface));
  color: var(--text);
  text-align: left;
  transition:
    border-color var(--duration-fast) ease,
    box-shadow var(--duration-fast) ease;
}
.detail-link:hover,
.detail-link:focus-visible {
  border-color: var(--border-strong);
  box-shadow: var(--shadow-sm);
}
.detail-link-title {
  font-size: 13.5px;
  font-weight: 600;
}
.detail-link-desc {
  color: var(--text-secondary);
  font-size: 12.5px;
  line-height: 1.5;
}
.detail-link-host {
  color: var(--text-tertiary);
  font-size: 11.5px;
}
.detail-link-icon {
  position: absolute;
  right: 14px;
  top: 50%;
  transform: translateY(-50%);
  color: var(--text-tertiary);
}
/* make detail-link the offset parent so icon can position inside */
.detail-link {
  position: relative;
  padding-right: 36px;
}

.detail-footer {
  display: flex;
  flex-direction: column;
  gap: 6px;
  padding-top: 16px;
  border-top: 1px solid var(--divider);
  color: var(--text-tertiary);
  font-size: 12px;
}
.detail-source {
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: 5px;
}
.detail-source-link {
  border: 0;
  background: none;
  color: var(--accent);
  font-size: 12px;
  text-decoration: underline;
  text-decoration-thickness: 1px;
  text-underline-offset: 2px;
}
.detail-source-link:hover {
  opacity: 0.8;
}
.detail-source-permission {
  padding: 1px 6px;
  border-radius: var(--radius-full);
  background: var(--surface-subtle);
  color: var(--text-tertiary);
  font-size: 11px;
}
.detail-dates {
  display: flex;
  flex-wrap: wrap;
  gap: 12px;
  font-variant-numeric: tabular-nums;
}

@media (prefers-reduced-motion: reduce) {
  .section-item,
  .section-search,
  .section-tag,
  .detail-link {
    transition-duration: 0.01ms;
  }
}
</style>
