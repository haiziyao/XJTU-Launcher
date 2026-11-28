<script setup lang="ts">
import { computed, ref, watch } from 'vue';
import {
  Bold,
  ChevronDown,
  ChevronUp,
  Code,
  FileDown,
  Heading2,
  Image as ImageIcon,
  Italic,
  List,
  ListOrdered,
  Pencil,
  Quote,
  Search,
  Sigma,
  Trash2,
  Underline,
} from 'lucide-vue-next';
import type { TeamExperiment, TeamExperimentInput } from '../../types';
import UiButton from '../../components/ui/UiButton.vue';
import SplitView from '../../components/ui/SplitView.vue';
import { renderMarkdown } from '../../shared/markdown';
import { bridge } from '../../shared/bridge';
import { errorText, localToday } from './format';

/**
 * 实验记录：左索引 + 右正文。选一条即读，编辑在同页切态；没有标题的正文自动
 * 单栏，不显示目录。列表接口不带正文，选中后再取详情。
 */
const props = defineProps<{ orgId: string; canWrite: boolean }>();
const emit = defineEmits<{ refresh: [] }>();
const experiments = defineModel<TeamExperiment[]>('experiments', { required: true });

const today = localToday();
const query = ref('');
const selectedId = ref('');
const editing = ref(false);
const creating = ref(false);
const draft = ref({ title: '', date: today, summary: '', bodyMarkdown: '' });
const body = ref('');
const bodyLoading = ref(false);
const saving = ref(false);
const error = ref('');
const listWidth = ref(300);

const filtered = computed(() => {
  const keyword = query.value.trim().toLowerCase();
  const sorted = [...experiments.value].sort((a, b) =>
    a.date < b.date ? 1 : a.date > b.date ? -1 : 0,
  );
  if (!keyword) return sorted;
  return sorted.filter((item) =>
    `${item.title} ${item.summary} ${item.recorder}`.toLowerCase().includes(keyword),
  );
});

/** 按月分组，索引里只显示真实存在的月份。 */
const groups = computed(() => {
  const result: { key: string; title: string; items: TeamExperiment[] }[] = [];
  for (const item of filtered.value) {
    const key = item.date.slice(0, 7);
    let group = result.find((entry) => entry.key === key);
    if (!group) {
      group = { key, title: `${key.slice(0, 4)} 年 ${Number(key.slice(5))} 月`, items: [] };
      result.push(group);
    }
    group.items.push(item);
  }
  return result;
});

const selected = computed(
  () => experiments.value.find((item) => item.id === selectedId.value) ?? null,
);
const bodyHtml = computed(() => (body.value ? renderMarkdown(body.value) : ''));
/** 目录取正文里的二级标题；没有标题时右侧目录整列不出现。 */
const outline = computed(() =>
  [...body.value.matchAll(/^##\s+(.+)$/gm)].map((match, index) => ({
    id: `h-${index}`,
    title: match[1].trim(),
  })),
);
const dirty = computed(() => {
  if (creating.value) return draft.value.title.trim().length > 0;
  const item = selected.value;
  if (!item) return false;
  return (
    draft.value.title !== item.title ||
    draft.value.date !== item.date ||
    draft.value.summary !== item.summary ||
    draft.value.bodyMarkdown !== body.value
  );
});
const index = computed(() => experiments.value.findIndex((item) => item.id === selectedId.value));

watch(
  () => experiments.value,
  (list) => {
    if (creating.value) return;
    if (!selectedId.value || !list.some((item) => item.id === selectedId.value)) {
      selectedId.value = list[0]?.id ?? '';
    }
  },
  { immediate: true },
);

watch(selectedId, async (id) => {
  error.value = '';
  if (!id) {
    body.value = '';
    bodyLoading.value = false;
    return;
  }
  bodyLoading.value = true;
  try {
    const detail = await bridge.teamworkExperiment(props.orgId, id);
    // 快速切换记录时，丢掉已经过期的响应。
    if (selectedId.value !== id) return;
    body.value = detail.bodyMarkdown ?? '';
    // 详情还带回最新的标题、更新时间和图片数，顺手同步到索引。新建后列表
    // 还没刷新时不要动数组，否则下面的「列表里没有就选第一条」会把新记录丢掉。
    if (experiments.value.some((entry) => entry.id === id)) {
      experiments.value = experiments.value.map((entry) =>
        entry.id === id ? { ...entry, ...detail } : entry,
      );
    }
  } catch (value) {
    if (selectedId.value !== id) return;
    body.value = '';
    error.value = errorText(value);
  } finally {
    if (selectedId.value === id) bodyLoading.value = false;
  }
});

function select(id: string) {
  selectedId.value = id;
  editing.value = false;
  creating.value = false;
}

function closeDetail() {
  selectedId.value = '';
  creating.value = false;
  editing.value = false;
}

function startEdit() {
  const item = selected.value;
  if (!item || !props.canWrite) return;
  draft.value = {
    title: item.title,
    date: item.date,
    summary: item.summary,
    bodyMarkdown: body.value,
  };
  creating.value = false;
  editing.value = true;
}

function startCreate() {
  if (!props.canWrite) return;
  creating.value = true;
  editing.value = true;
  error.value = '';
  selectedId.value = '';
  body.value = '';
  draft.value = { title: '', date: today, summary: '', bodyMarkdown: '' };
}

function cancelEdit() {
  editing.value = false;
  if (creating.value) {
    creating.value = false;
    selectedId.value = experiments.value[0]?.id ?? '';
    return;
  }
  if (selected.value) {
    draft.value = {
      title: selected.value.title,
      date: selected.value.date,
      summary: selected.value.summary,
      bodyMarkdown: body.value,
    };
  }
}

async function save() {
  if (saving.value) return;
  const title = draft.value.title.trim() || '未命名实验记录';
  const input: TeamExperimentInput = {
    orgId: props.orgId,
    title,
    date: draft.value.date || today,
    summary: draft.value.summary,
    bodyMarkdown: draft.value.bodyMarkdown,
  };
  saving.value = true;
  error.value = '';
  try {
    if (creating.value) {
      const created = await bridge.teamworkCreateExperiment(input);
      creating.value = false;
      editing.value = false;
      body.value = draft.value.bodyMarkdown;
      selectedId.value = created.id;
      emit('refresh');
    } else {
      const item = selected.value;
      if (!item) return;
      await bridge.teamworkUpdateExperiment(item.id, input);
      body.value = draft.value.bodyMarkdown;
      editing.value = false;
      emit('refresh');
    }
  } catch (value) {
    error.value = errorText(value);
  } finally {
    saving.value = false;
  }
}

async function remove() {
  const item = selected.value;
  if (!item || !props.canWrite || saving.value) return;
  saving.value = true;
  error.value = '';
  try {
    await bridge.teamworkDeleteExperiment(props.orgId, item.id);
    selectedId.value = '';
    body.value = '';
    editing.value = false;
    emit('refresh');
  } catch (value) {
    error.value = errorText(value);
  } finally {
    saving.value = false;
  }
}

function step(offset: number) {
  const next = experiments.value[index.value + offset];
  if (next) select(next.id);
}

defineExpose({ startCreate, select });

const shortDate = (date: string) => date.slice(5);
</script>

<template>
  <SplitView
    v-model:width="listWidth"
    :detail-open="!!selectedId || creating"
    list-label="实验记录索引"
    detail-label="实验记录正文"
    @back="closeDetail"
  >
    <template #list>
      <div class="tw-search">
        <Search :size="13" />
        <input
          v-model="query"
          type="search"
          placeholder="搜索标题、正文或记录人"
          aria-label="搜索实验记录"
        />
      </div>
      <div class="tw-index">
        <template v-for="group in groups" :key="group.key">
          <div class="tw-month">{{ group.title }} · {{ group.items.length }}</div>
          <button
            v-for="item in group.items"
            :key="item.id"
            class="tw-entry"
            :class="{ on: item.id === selectedId }"
            :aria-current="item.id === selectedId ? 'true' : undefined"
            @click="select(item.id)"
          >
            <span class="et">{{ item.title }}</span>
            <span class="ex">{{ item.summary }}</span>
            <span class="ed">
              {{ shortDate(item.date) }}<span>{{ item.recorder }}</span>
              <span v-if="item.imageCount"><ImageIcon :size="11" />{{ item.imageCount }}</span>
              <span v-if="editing && item.id === selectedId" class="editing">编辑中</span>
            </span>
          </button>
        </template>
        <p v-if="!filtered.length" class="tw-empty">没有匹配的记录。</p>
      </div>
    </template>

    <template #detail>
      <div v-if="selected || creating" class="tw-reader">
        <div v-if="selected && !editing" class="tw-reader-bar">
          <span>记录于 {{ selected.date }}</span
          ><span>·</span><span>{{ selected.recorder }}</span>
          <span class="grow"></span>
          <UiButton v-if="canWrite" size="sm" variant="ghost" :disabled="saving" @click="remove"
            ><Trash2 :size="13" /><span>删除</span></UiButton
          >
          <UiButton size="sm" variant="ghost" disabled
            ><FileDown :size="13" /><span>导出 .md</span></UiButton
          >
          <UiButton v-if="canWrite" size="sm" :disabled="bodyLoading || !!error" @click="startEdit"
            ><Pencil :size="13" /><span>编辑</span></UiButton
          >
        </div>
        <div v-else-if="editing" class="tw-toolbar">
          <span class="tw-tool" title="标题"><Heading2 :size="15" /></span>
          <span class="tw-tool" title="粗体"><Bold :size="15" /></span>
          <span class="tw-tool" title="斜体"><Italic :size="15" /></span>
          <span class="tw-tool" title="下划线"><Underline :size="15" /></span>
          <span class="tw-tool-sep"></span>
          <span class="tw-tool" title="无序列表"><List :size="15" /></span>
          <span class="tw-tool" title="有序列表"><ListOrdered :size="15" /></span>
          <span class="tw-tool" title="引用"><Quote :size="15" /></span>
          <span class="tw-tool-sep"></span>
          <span class="tw-tool" title="图片"><ImageIcon :size="15" /></span>
          <span class="tw-tool" title="公式"><Sigma :size="15" /></span>
          <span class="tw-tool" title="代码"><Code :size="15" /></span>
          <span class="hint">Markdown</span>
        </div>

        <p v-if="error" class="tw-empty tw-error">{{ error }}</p>

        <div class="tw-reader-scroll">
          <!-- 阅读态：正文按纸排，右侧目录只在有标题时出现。 -->
          <div v-if="!editing && selected" class="tw-paper" :class="{ single: !outline.length }">
            <article class="tw-doc">
              <h2>{{ selected.title }}</h2>
              <p v-if="selected.summary" class="tw-summary">{{ selected.summary }}</p>
              <p v-if="bodyLoading" class="tw-empty">正在读取正文…</p>
              <div v-else-if="bodyHtml" class="tw-doc-body" v-html="bodyHtml"></div>
              <p v-else class="tw-empty">这条记录还没有正文。</p>
              <div class="tw-doc-end">
                <span>更新于 {{ selected.updatedAt }}</span>
                <span v-if="selected.imageCount">· {{ selected.imageCount }} 张内联图片</span>
                <span class="grow"></span>
                <UiButton size="sm" variant="ghost" :disabled="index <= 0" @click="step(-1)">
                  <ChevronUp :size="13" /><span>上一条</span>
                </UiButton>
                <UiButton
                  size="sm"
                  variant="ghost"
                  :disabled="index >= experiments.length - 1"
                  @click="step(1)"
                >
                  <ChevronDown :size="13" /><span>下一条</span>
                </UiButton>
              </div>
            </article>
            <nav v-if="outline.length" class="tw-toc" aria-label="本文目录">
              <div class="tl">本文目录</div>
              <span v-for="item in outline" :key="item.id">{{ item.title }}</span>
            </nav>
          </div>

          <!-- 编辑态：同一栏切态，字段在上，正文在下；新建也从这里开始。 -->
          <div v-else-if="editing" class="tw-paper single">
            <article class="tw-doc">
              <div class="tw-fields">
                <label class="tw-field">
                  <span>标题</span>
                  <input v-model="draft.title" class="text-field" maxlength="120" />
                </label>
                <label class="tw-field date">
                  <span>日期</span>
                  <input v-model="draft.date" type="date" class="text-field" />
                </label>
                <label class="tw-field full">
                  <span>简介</span>
                  <input v-model="draft.summary" class="text-field" maxlength="500" />
                </label>
              </div>
              <label class="tw-field full">
                <span>正文（Markdown）</span>
                <textarea v-model="draft.bodyMarkdown" class="tw-editor" rows="16"></textarea>
              </label>
            </article>
          </div>
        </div>

        <div v-if="editing" class="tw-editor-foot">
          <span v-if="dirty" class="tw-dirty"><i class="tw-dot high"></i>有未保存的改动</span>
          <span v-else>{{ creating ? '填写标题后创建' : '没有改动' }}</span>
          <span class="grow"></span>
          <UiButton size="sm" :disabled="saving" @click="cancelEdit">取消</UiButton>
          <UiButton size="sm" variant="primary" :disabled="!dirty || saving" @click="save">{{
            saving ? '保存中…' : creating ? '创建' : '保存'
          }}</UiButton>
        </div>
      </div>
      <p v-else class="tw-empty">从左侧选一条记录。</p>
    </template>
  </SplitView>
</template>

<style scoped>
.tw-search {
  display: flex;
  align-items: center;
  gap: 7px;
  height: 30px;
  margin-bottom: 6px;
  padding: 0 9px;
  border: 1px solid var(--control-border);
  border-radius: var(--radius-sm);
  background: var(--control-bg);
  color: var(--text-tertiary);
  box-shadow: var(--shadow-xs);
}
.tw-search input {
  width: 100%;
  min-width: 0;
  border: 0;
  background: transparent;
  color: var(--text);
  font-size: 12.5px;
  outline: none;
}
.tw-index {
  padding-right: 4px;
}
.tw-month {
  padding: 14px 8px 6px;
  color: var(--text-tertiary);
  font-size: 11.5px;
  font-variant-numeric: tabular-nums;
}
.tw-entry {
  display: block;
  width: 100%;
  padding: 9px 10px 10px;
  border: 0;
  border-left: 2px solid transparent;
  border-radius: var(--radius);
  background: transparent;
  text-align: left;
}
.tw-entry:hover {
  background: var(--surface-hover);
}
.tw-entry:focus-visible {
  outline: none;
  box-shadow: var(--focus-ring);
}
.tw-entry.on {
  border-left-color: var(--accent);
  border-radius: 0 var(--radius) var(--radius) 0;
  background: var(--surface);
  box-shadow: var(--shadow-xs);
}
.tw-entry .et {
  display: block;
  color: var(--text);
  font-size: 12.5px;
  font-weight: 500;
  line-height: 1.5;
}
.tw-entry .ex {
  display: block;
  margin-top: 3px;
  overflow: hidden;
  color: var(--text-tertiary);
  font-size: 11.5px;
  line-height: 1.5;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.tw-entry .ed {
  display: flex;
  align-items: center;
  gap: 8px;
  margin-top: 5px;
  color: var(--text-tertiary);
  font-size: 11px;
  font-variant-numeric: tabular-nums;
}
.tw-entry .ed > span {
  display: inline-flex;
  align-items: center;
  gap: 2px;
}
.tw-entry .editing {
  color: var(--warning);
}

.tw-reader {
  display: flex;
  flex-direction: column;
  height: 100%;
  min-height: 0;
}
.tw-reader-bar {
  display: flex;
  align-items: center;
  gap: 8px;
  height: 30px;
  flex-shrink: 0;
  padding-bottom: 12px;
  color: var(--text-tertiary);
  font-size: 12px;
}
.tw-reader-bar .grow {
  flex: 1;
}
.tw-toolbar {
  display: flex;
  align-items: center;
  gap: 1px;
  height: 34px;
  flex-shrink: 0;
  padding-bottom: 8px;
  border-bottom: 1px solid var(--border);
}
.tw-tool {
  display: grid;
  place-items: center;
  min-width: 26px;
  height: 26px;
  border-radius: var(--radius-sm);
  color: var(--text-tertiary);
}
.tw-tool-sep {
  width: 1px;
  height: 14px;
  margin: 0 5px;
  background: var(--border);
}
.tw-toolbar .hint {
  margin-left: auto;
  color: var(--text-tertiary);
  font-size: 11.5px;
}
.tw-reader-scroll {
  flex: 1;
  min-height: 0;
  overflow-y: auto;
  scrollbar-gutter: stable;
}
.tw-paper {
  display: grid;
  grid-template-columns: minmax(0, 640px) 128px;
  justify-content: center;
  gap: 28px;
  padding: 8px 0 40px;
}
.tw-paper.single {
  grid-template-columns: minmax(0, 640px);
}
.tw-doc {
  min-width: 0;
  color: var(--text);
  font-size: 14px;
  line-height: 1.9;
}
.tw-doc h2 {
  margin: 0 0 12px;
  font-size: 19px;
  font-weight: 600;
  line-height: 1.45;
}
.tw-summary {
  margin-bottom: 20px;
  padding: 12px 14px;
  border-radius: var(--radius);
  background: var(--surface-subtle);
  color: var(--text-secondary);
  font-size: 13px;
  line-height: 1.8;
}
.tw-doc-end {
  display: flex;
  align-items: center;
  gap: 8px;
  margin-top: 30px;
  padding-top: 16px;
  border-top: 1px solid var(--border);
  color: var(--text-tertiary);
  font-size: 11.5px;
}
.tw-doc-end .grow {
  flex: 1;
}
.tw-toc {
  align-self: start;
  position: sticky;
  top: 0;
  padding-top: 6px;
  font-size: 12px;
}
.tw-toc .tl {
  margin-bottom: 8px;
  color: var(--text-tertiary);
  font-size: 11px;
}
.tw-toc span {
  display: block;
  padding: 3px 0 3px 9px;
  border-left: 1px solid var(--border);
  color: var(--text-tertiary);
  line-height: 1.6;
}
.tw-fields {
  display: grid;
  grid-template-columns: minmax(0, 1fr) 148px;
  gap: 10px;
  margin-bottom: 18px;
}
.tw-field {
  display: block;
}
.tw-field.full {
  grid-column: 1 / -1;
  margin-top: 10px;
}
.tw-field > span {
  display: block;
  margin-bottom: 5px;
  color: var(--text-tertiary);
  font-size: 11.5px;
}
.tw-editor {
  width: 100%;
  min-height: 280px;
  padding: 10px 12px;
  border: 1px solid var(--control-border);
  border-radius: var(--radius-sm);
  background: var(--control-bg);
  color: var(--text);
  font-family: var(--font-mono);
  font-size: 12.5px;
  line-height: 1.8;
  resize: vertical;
}
.tw-editor:focus-visible,
.tw-field :deep(.text-field:focus-visible) {
  outline: none;
  border-color: var(--accent);
  box-shadow: var(--focus-ring);
}
.tw-editor-foot {
  display: flex;
  align-items: center;
  gap: 10px;
  flex-shrink: 0;
  margin-top: 8px;
  padding-top: 10px;
  border-top: 1px solid var(--border);
  color: var(--text-tertiary);
  font-size: 11.5px;
}
.tw-editor-foot .grow {
  flex: 1;
}
.tw-dirty {
  display: flex;
  align-items: center;
  gap: 5px;
  color: var(--warning);
}
.tw-error {
  color: var(--danger);
}
</style>
