<script setup lang="ts">
import { computed, ref } from 'vue';
import { Download, Plus } from 'lucide-vue-next';
import type { TeamExperiment, TeamFile, TeamProject, TeamTodo } from '../../types';
import UiButton from '../../components/ui/UiButton.vue';
import TeamOverview from './TeamOverview.vue';
import TeamRecords from './TeamRecords.vue';
import TeamTodos from './TeamTodos.vue';
import TeamFiles from './TeamFiles.vue';
import {
  experiments as demoExperiments,
  files as demoFiles,
  project as demoProject,
  storage as demoStorage,
  todos as demoTodos,
} from './demo';

/**
 * Team Work 插件页。接口尚未上线，数据来自 `demo.ts`，页头会标注「示例数据」；
 * 接入 `/api/team` 后换成 bridge 读取，其余组件按 props 拿数据，不需要改。
 */
type TabId = 'overview' | 'records' | 'todos' | 'files';

const project = ref<TeamProject>({ ...demoProject, members: [...demoProject.members] });
const experiments = ref<TeamExperiment[]>(demoExperiments.map((item) => ({ ...item })));
const todos = ref<TeamTodo[]>(demoTodos.map((item) => ({ ...item })));
const files = ref<TeamFile[]>(demoFiles.map((item) => ({ ...item })));
const storage = demoStorage;

const tab = ref<TabId>('overview');
const tabs = computed(() => [
  { id: 'overview' as const, title: '概览', count: 0 },
  { id: 'records' as const, title: '实验记录', count: experiments.value.length },
  {
    id: 'todos' as const,
    title: '待办',
    count: todos.value.filter((item) => !item.doneAt && !item.deletedAt).length,
  },
  { id: 'files' as const, title: '文件', count: storage.fileCount },
]);

const openTodos = computed(() =>
  todos.value.filter((item) => !item.doneAt && !item.deletedAt).slice(0, 2),
);
const attachments = computed(() => files.value.slice(0, 2));

const heading = computed(() => {
  switch (tab.value) {
    case 'records':
      return '实验记录';
    case 'todos':
      return '待办';
    case 'files':
      return '文件';
    default:
      return '';
  }
});

function addExperiment() {
  const draft: TeamExperiment = {
    id: `local-${Date.now()}`,
    title: '未命名实验记录',
    recorder: project.value.members[0]?.name ?? '',
    date: new Date().toISOString().slice(0, 10),
    summary: '',
    imageCount: 0,
    updatedAt: '刚刚',
    bodyMarkdown: '',
  };
  experiments.value = [draft, ...experiments.value];
  tab.value = 'records';
}
</script>

<template>
  <div class="tw-page">
    <header class="page-header tw-head">
      <div class="page-header-copy">
        <div v-if="tab === 'overview'" class="tw-org">
          <b>{{ project.members.length }} 人</b>
          <span>·</span>
          <span>指导教师 {{ project.advisor || '未填写' }}</span>
          <span class="tw-sample">示例数据</span>
        </div>
        <div v-else class="tw-crumb">
          <span>项目</span><span>/</span><b>{{ heading }}</b>
          <span class="tw-sample">示例数据</span>
        </div>
        <h1>{{ tab === 'overview' ? project.name : heading }}</h1>
      </div>
      <div class="page-header-actions">
        <template v-if="tab === 'overview'">
          <UiButton><Download :size="14" /><span>导出项目</span></UiButton>
          <UiButton variant="primary" @click="addExperiment">
            <Plus :size="14" /><span>新建实验</span>
          </UiButton>
        </template>
        <template v-else-if="tab === 'records'">
          <UiButton variant="primary" @click="addExperiment">
            <Plus :size="14" /><span>新建实验</span>
          </UiButton>
        </template>
        <template v-else-if="tab === 'todos'">
          <UiButton variant="primary" disabled> <Plus :size="14" /><span>新建待办</span> </UiButton>
        </template>
        <template v-else>
          <UiButton disabled><Plus :size="14" /><span>上传</span></UiButton>
        </template>
      </div>
    </header>

    <nav class="tw-tabs" role="tablist" aria-label="Team Work 分区">
      <button
        v-for="item in tabs"
        :key="item.id"
        role="tab"
        :aria-selected="tab === item.id"
        class="tw-tab"
        :class="{ on: tab === item.id }"
        @click="tab = item.id"
      >
        {{ item.title }}<span v-if="item.count" class="n">{{ item.count }}</span>
      </button>
    </nav>

    <div class="tw-body">
      <TeamOverview
        v-if="tab === 'overview'"
        :project="project"
        :experiments="experiments"
        :todos="openTodos"
        :attachments="attachments"
        @open-record="tab = 'records'"
        @open-todos="tab = 'todos'"
        @open-files="tab = 'files'"
      />
      <TeamRecords v-else-if="tab === 'records'" v-model:experiments="experiments" />
      <TeamTodos v-else-if="tab === 'todos'" v-model:todos="todos" />
      <TeamFiles v-else v-model:files="files" :storage="storage" />
    </div>
  </div>
</template>

<style scoped>
/* 页面撑满内容区，面板内部滚动；减法与 .campus-v2 一致（内容区上下内边距）。 */
.tw-page {
  display: flex;
  flex-direction: column;
  height: calc(100vh - 68px);
  min-height: 420px;
}
.mac-native .tw-page {
  height: calc(100vh - 80px);
}
.tw-head {
  margin-bottom: 0;
  flex-shrink: 0;
}
.tw-head h1 {
  overflow: hidden;
  text-overflow: ellipsis;
}
.tw-org,
.tw-crumb {
  display: flex;
  align-items: center;
  gap: 6px;
  margin-bottom: 6px;
  color: var(--text-tertiary);
  font-size: 12px;
}
.tw-org b,
.tw-crumb b {
  color: var(--text-secondary);
  font-weight: 500;
}
/* 数据还没接上真实接口，必须让看的人一眼知道。 */
.tw-sample {
  margin-left: 4px;
  padding: 1px 6px;
  border-radius: var(--radius-full);
  background: var(--warning-soft);
  color: var(--warning);
  font-size: 11px;
}
.tw-tabs {
  display: flex;
  align-items: center;
  gap: 2px;
  margin-top: 14px;
  flex-shrink: 0;
}
.tw-tab {
  display: flex;
  align-items: center;
  gap: 5px;
  height: 28px;
  padding: 0 11px;
  border: 0;
  border-radius: var(--radius-sm);
  background: transparent;
  color: var(--text-secondary);
  font-size: 13px;
  white-space: nowrap;
  transition:
    background var(--duration-fast) ease,
    color var(--duration) ease;
}
.tw-tab:hover:not(.on) {
  background: var(--surface-hover);
  color: var(--text);
}
.tw-tab:focus-visible {
  outline: none;
  box-shadow: var(--focus-ring);
}
.tw-tab .n {
  color: var(--text-tertiary);
  font-size: 11.5px;
  font-variant-numeric: tabular-nums;
}
.tw-tab.on {
  background: var(--surface-subtle);
  color: var(--text);
  font-weight: 500;
}
.tw-tab.on .n {
  color: var(--text-secondary);
}
/* 一个面板、一条分隔线，页签下方不再叠卡片。 */
.tw-body {
  flex: 1;
  min-height: 0;
  margin-top: 14px;
  padding-top: 18px;
  border-top: 1px solid var(--border);
}
</style>
