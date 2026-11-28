<script setup lang="ts">
import { computed, ref } from 'vue';
import { Search } from 'lucide-vue-next';
import type { TeamFile, TeamStorage } from '../../types';
import { fileKind, fileLabel, formatSize, type FileKind } from './format';

/**
 * 文件：一行存储说明 + 搜索与类型 chip + 表格。上传、下载、改名、删除都依赖
 * 组长令牌与思源 media，接口未接入前这些操作不可用。
 */
const files = defineModel<TeamFile[]>('files', { required: true });
defineProps<{ storage: TeamStorage }>();

const query = ref('');
const kind = ref<'all' | FileKind>('all');

const kinds: { id: 'all' | FileKind; label: string }[] = [
  { id: 'all', label: '全部' },
  { id: 'image', label: '图片' },
  { id: 'pdf', label: 'PDF' },
  { id: 'word', label: 'Word' },
  { id: 'sheet', label: 'Excel' },
];

const counts = computed(() => {
  const result: Record<string, number> = { all: files.value.length };
  for (const item of files.value) {
    const key = fileKind(item);
    result[key] = (result[key] ?? 0) + 1;
  }
  return result;
});
/** 只保留真实有文件的类型，不补 0 的占位。 */
const chips = computed(() => kinds.filter((item) => item.id === 'all' || counts.value[item.id]));

const visible = computed(() => {
  const keyword = query.value.trim().toLowerCase();
  return files.value
    .filter((item) => kind.value === 'all' || fileKind(item) === kind.value)
    .filter((item) => !keyword || item.name.toLowerCase().includes(keyword));
});
/** 图片与 PDF 可以在应用内预览，其余只提供下载。 */
const canPreview = (file: TeamFile) => ['image', 'pdf'].includes(fileKind(file));
</script>

<template>
  <div class="tw-scroll">
    <div class="tw-storage">
      <span>思源学堂网盘</span><span class="sep"></span>
      <span>{{ storage.fileCount }} 个文件 · {{ formatSize(storage.totalBytes) }}</span>
      <span class="sep"></span>
      <span v-if="storage.leaderToken === 'active'">
        组长令牌有效，{{ storage.expiresAt }} 到期
      </span>
      <span v-else class="expired">组长令牌已过期，需要组长重新授权</span>
    </div>

    <div class="tw-tools">
      <div class="tw-search">
        <Search :size="13" />
        <input v-model="query" type="search" placeholder="搜索文件名" aria-label="搜索文件名" />
      </div>
      <div class="tw-chips" role="group" aria-label="按类型筛选">
        <button
          v-for="item in chips"
          :key="item.id"
          class="tw-chip"
          :class="{ on: kind === item.id }"
          :aria-pressed="kind === item.id"
          @click="kind = item.id"
        >
          {{ item.label }} {{ counts[item.id] }}
        </button>
      </div>
      <span class="tw-sort">按修改时间倒序</span>
    </div>

    <table class="tw-table">
      <thead>
        <tr>
          <th scope="col">名称</th>
          <th scope="col" class="num">大小</th>
          <th scope="col" class="num">修改时间</th>
          <th scope="col"><span class="sr-only">操作</span></th>
        </tr>
      </thead>
      <tbody>
        <tr v-for="item in visible" :key="item.id">
          <td>
            <span class="nm">
              <span class="tw-fi" :class="fileKind(item)">{{ fileLabel(item) }}</span>
              <span class="name" :title="item.name">{{ item.name }}</span>
            </span>
          </td>
          <td class="num">{{ formatSize(item.size) }}</td>
          <td class="num">{{ item.modifiedAt.slice(5) }}</td>
          <td class="act">
            <span>{{ canPreview(item) ? '预览' : '下载' }}</span>
            <span>更多</span>
          </td>
        </tr>
      </tbody>
    </table>
    <p v-if="!visible.length" class="tw-empty">没有匹配的文件。</p>
    <div class="tw-foot">
      <span>显示 {{ visible.length }} / {{ storage.fileCount }} 个文件</span>
      <span class="grow"></span>
      <span>接口接入后这里会分页加载</span>
    </div>
  </div>
</template>

<style scoped>
.tw-scroll {
  height: 100%;
  overflow-y: auto;
  scrollbar-gutter: stable;
}
.tw-storage {
  display: flex;
  align-items: center;
  gap: 8px;
  padding-bottom: 14px;
  border-bottom: 1px solid var(--border);
  color: var(--text-tertiary);
  font-size: 12px;
  font-variant-numeric: tabular-nums;
}
.tw-storage .sep {
  width: 1px;
  height: 11px;
  background: var(--border);
}
.tw-storage .expired {
  color: var(--danger);
}
.tw-tools {
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 14px 0 6px;
}
.tw-search {
  display: flex;
  align-items: center;
  gap: 7px;
  width: 260px;
  height: 30px;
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
.tw-chips {
  display: flex;
  align-items: center;
  gap: 6px;
}
.tw-chip {
  display: inline-flex;
  align-items: center;
  height: 24px;
  padding: 0 9px;
  border: 1px solid transparent;
  border-radius: var(--radius-full);
  background: transparent;
  color: var(--text-secondary);
  font-size: 12px;
  font-variant-numeric: tabular-nums;
}
.tw-chip:hover:not(.on) {
  background: var(--surface-hover);
}
.tw-chip.on {
  border-color: var(--control-border);
  background: var(--control-bg);
  color: var(--text);
  box-shadow: var(--shadow-xs);
}
.tw-chip:focus-visible {
  outline: none;
  box-shadow: var(--focus-ring);
}
.tw-sort {
  margin-left: auto;
  color: var(--text-tertiary);
  font-size: 11.5px;
}
.tw-table {
  width: 100%;
  border-collapse: collapse;
}
.tw-table th {
  padding: 10px 8px;
  border-bottom: 1px solid var(--border);
  color: var(--text-tertiary);
  font-size: 11.5px;
  font-weight: 400;
  text-align: left;
}
.tw-table td {
  height: 44px;
  padding: 0 8px;
  border-bottom: 1px solid var(--divider);
  font-size: 12.5px;
  font-variant-numeric: tabular-nums;
}
.tw-table tbody tr:hover {
  background: var(--surface-hover);
}
.tw-table .num {
  width: 100px;
  color: var(--text-tertiary);
  white-space: nowrap;
}
.tw-table .nm {
  display: flex;
  align-items: center;
  gap: 9px;
  min-width: 0;
}
.tw-table .name {
  overflow: hidden;
  color: var(--text);
  text-overflow: ellipsis;
  white-space: nowrap;
}
.tw-table .act {
  width: 110px;
  color: var(--text-tertiary);
  text-align: right;
  white-space: nowrap;
}
.tw-table .act span + span {
  margin-left: 10px;
}
.sr-only {
  position: absolute;
  width: 1px;
  height: 1px;
  margin: -1px;
  padding: 0;
  overflow: hidden;
  clip: rect(0 0 0 0);
  white-space: nowrap;
  border: 0;
}
.tw-foot {
  display: flex;
  align-items: center;
  padding: 12px 8px 0;
  color: var(--text-tertiary);
  font-size: 11.5px;
}
.tw-foot .grow {
  flex: 1;
}
</style>
