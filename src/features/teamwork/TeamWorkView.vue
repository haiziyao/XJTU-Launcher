<script setup lang="ts">
import { computed, nextTick, ref } from 'vue';
import { ask } from '@tauri-apps/plugin-dialog';
import { ArrowLeft, Download, LoaderCircle, Plus, RefreshCw } from 'lucide-vue-next';
import type {
  TeamExperiment,
  TeamFile,
  TeamOrganization,
  TeamProject,
  TeamStorage,
  TeamTodo,
} from '../../types';
import UiButton from '../../components/ui/UiButton.vue';
import { bridge } from '../../shared/bridge';
import TeamOverview from './TeamOverview.vue';
import TeamRecords from './TeamRecords.vue';
import TeamTodos from './TeamTodos.vue';
import TeamFiles from './TeamFiles.vue';
import TeamChooser from './TeamChooser.vue';
import TeamCreateDialog from './TeamCreateDialog.vue';
import TeamMembersPanel from './TeamMembersPanel.vue';
import {
  canWrite as roleCanWrite,
  dissolveConfirmText,
  errorText,
  isLeader as roleIsLeader,
} from './format';

/**
 * Team Work 插件页。数据按 组织 → 项目 → 实验 / 待办 / 文件 / 存储 从 ApiHub
 * 读取；写操作成功后只刷新对应列表，版式与参考图保持一致。
 *
 * 进入页面时先读组织列表：上次打开且在列表里的团队优先，只有一个团队时
 * 直接进入，多个团队且没有可恢复的选择就停在团队列表；页头团队名可随时
 * 打开切换面板。
 */
type TabId = 'overview' | 'records' | 'todos' | 'files' | 'members';
type LoadState = 'loading' | 'ready' | 'empty' | 'error';
type Screen = 'loading' | 'error' | 'chooser' | 'detail';

const organizations = ref<TeamOrganization[]>([]);
const current = ref<TeamOrganization | null>(null);
const project = ref<TeamProject | null>(null);
const experiments = ref<TeamExperiment[]>([]);
const todos = ref<TeamTodo[]>([]);
const files = ref<TeamFile[]>([]);
const storage = ref<TeamStorage | null>(null);

const screen = ref<Screen>('loading');
const state = ref<LoadState>('loading');
const error = ref('');
const emptyText = ref('');
/** 写操作失败时留在页面顶部，不清空已经读到的数据。 */
const actionError = ref('');
/** 上传、下载、删除成功的落地提示。 */
const notice = ref('');
const creatingTodo = ref(false);

const createOpen = ref(false);
const creating = ref(false);
const createError = ref('');

const tab = ref<TabId>('overview');
const records = ref<{ startCreate: () => void; select: (id: string) => void } | null>(null);
const filesPanel = ref<{ upload: () => void } | null>(null);

/** 切换团队后丢弃旧团队的响应，避免把上一个组织的数据写回页面。 */
let detailToken = 0;

const canWrite = computed(() => roleCanWrite(current.value?.role));
const isLeader = computed(() => roleIsLeader(current.value?.role));
const tabs = computed(() => [
  { id: 'overview' as const, title: '概览', count: 0 },
  { id: 'records' as const, title: '实验记录', count: experiments.value.length },
  {
    id: 'todos' as const,
    title: '待办',
    count: todos.value.filter((item) => !item.doneAt && !item.deletedAt).length,
  },
  { id: 'files' as const, title: '文件', count: storage.value?.fileCount ?? files.value.length },
  { id: 'members' as const, title: '成员', count: project.value?.members.length ?? 0 },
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
    case 'members':
      return '成员';
    default:
      return '';
  }
});

/** 启动时决定停在团队列表还是直接进入某个团队。 */
async function boot() {
  detailToken += 1;
  screen.value = 'loading';
  state.value = 'loading';
  error.value = '';
  actionError.value = '';
  notice.value = '';
  organizations.value = [];
  current.value = null;
  project.value = null;

  try {
    const list = await bridge.teamworkOrganizations();
    organizations.value = Array.isArray(list) ? list : [];
    // 总是先落在团队列表：选择团队、看各组的概况，再进入内容。
    screen.value = 'chooser';
  } catch (value) {
    error.value = errorText(value);
    screen.value = 'error';
  }
}

/** 进入一个团队：记住选择，再拉项目与各页数据。 */
async function enter(org: TeamOrganization) {
  current.value = org;
  tab.value = 'overview';
  screen.value = 'detail';
  void rememberOrg(org.id);
  await loadDetail(org);
}

/** 从团队内容返回团队列表，顺带刷新列表里的成员数。 */
async function backToList() {
  detailToken += 1;
  current.value = null;
  project.value = null;
  state.value = 'ready';
  actionError.value = '';
  notice.value = '';
  screen.value = 'chooser';
  try {
    const list = await bridge.teamworkOrganizations();
    organizations.value = Array.isArray(list) ? list : [];
  } catch {
    /* 列表刷新失败时保留上一次结果，用户仍可点进去 */
  }
}

/** 记住上次选择是尽力而为，失败不影响进入团队。 */
async function rememberOrg(orgId: string) {
  try {
    await bridge.teamworkSetLastOrg(orgId);
  } catch {
    /* 下次打开退回团队列表即可 */
  }
}

async function loadDetail(org: TeamOrganization) {
  const token = ++detailToken;
  state.value = 'loading';
  error.value = '';
  emptyText.value = '';
  actionError.value = '';
  notice.value = '';
  project.value = null;
  experiments.value = [];
  todos.value = [];
  files.value = [];
  storage.value = null;

  try {
    let projectValue: TeamProject;
    try {
      projectValue = await bridge.teamworkProject(org.id);
    } catch (value) {
      if (token !== detailToken) return;
      const text = errorText(value);
      // 组织还没有项目时三个项目级接口都会 404；这时给空状态而不是错误态。
      if (text.includes('没有找到该项目')) {
        emptyText.value = '这个组织还没有项目。';
        state.value = 'empty';
        return;
      }
      throw value;
    }
    if (token !== detailToken) return;
    project.value = projectValue;

    const [recordsValue, todosValue, filesValue, storageValue] = await Promise.all([
      bridge.teamworkExperiments(org.id),
      bridge.teamworkTodos(org.id),
      bridge.teamworkFiles(org.id),
      bridge.teamworkStorage(org.id),
    ]);
    if (token !== detailToken) return;
    experiments.value = Array.isArray(recordsValue) ? recordsValue : [];
    todos.value = Array.isArray(todosValue) ? todosValue : [];
    files.value = Array.isArray(filesValue) ? filesValue : [];
    storage.value = storageValue;
    state.value = 'ready';
  } catch (value) {
    if (token !== detailToken) return;
    error.value = errorText(value);
    state.value = 'error';
  }
}

function retryDetail() {
  if (current.value) void loadDetail(current.value);
}

function openCreate() {
  createError.value = '';
  createOpen.value = true;
}

async function createOrg(payload: { name: string; projectName: string }) {
  if (creating.value) return;
  creating.value = true;
  createError.value = '';
  try {
    const created = await bridge.teamworkCreateOrg(payload.name, payload.projectName);
    let list: TeamOrganization[] = [];
    try {
      const value = await bridge.teamworkOrganizations();
      list = Array.isArray(value) ? value : [];
    } catch {
      // 创建已经成功；组织列表刷新失败不能把用户困在弹层里再点一次。
    }
    organizations.value = list;
    const fallback: TeamOrganization | null = created?.id
      ? {
          id: created.id,
          name: created.name ?? payload.name,
          role: created.role ?? 'leader',
          memberCount: created.memberCount ?? 1,
        }
      : null;
    const target =
      (created?.id && list.find((org) => org.id === created.id)) ||
      list.find((org) => org.name === payload.name) ||
      fallback ||
      list[0];
    if (target) {
      if (!organizations.value.length) organizations.value = [target];
      createOpen.value = false;
      await enter(target);
    } else {
      createOpen.value = false;
      screen.value = 'chooser';
    }
  } catch (value) {
    createError.value = errorText(value);
  } finally {
    creating.value = false;
  }
}

/** 组长解散当前团队；确认文案写明记录与文件索引会被删除且不可恢复。 */
async function dissolve() {
  const org = current.value;
  if (!org || !isLeader.value) return;
  const confirmed = await ask(dissolveConfirmText(org.name), {
    title: '解散团队',
    kind: 'warning',
    okLabel: '解散团队',
    cancelLabel: '取消',
  });
  if (!confirmed) return;
  actionError.value = '';
  try {
    await bridge.teamworkDeleteOrg(org.id);
    await boot();
  } catch (value) {
    actionError.value = errorText(value);
  }
}

/** 成员增删后刷新项目里的成员数与头像；失败时保留旧数据。 */
async function reloadProject() {
  const org = current.value;
  if (!org) return;
  try {
    const value = await bridge.teamworkProject(org.id);
    if (current.value?.id === org.id) project.value = value;
  } catch {
    /* 概览保留上一次的成员信息 */
  }
}

async function reloadExperiments() {
  const org = current.value;
  if (!org) return;
  actionError.value = '';
  try {
    const value = await bridge.teamworkExperiments(org.id);
    if (current.value?.id !== org.id) return;
    experiments.value = Array.isArray(value) ? value : [];
  } catch (value) {
    if (current.value?.id === org.id) actionError.value = errorText(value);
  }
}

async function reloadTodos() {
  const org = current.value;
  if (!org) return;
  actionError.value = '';
  try {
    const value = await bridge.teamworkTodos(org.id);
    if (current.value?.id !== org.id) return;
    todos.value = Array.isArray(value) ? value : [];
  } catch (value) {
    if (current.value?.id === org.id) actionError.value = errorText(value);
  }
}

/** 上传 / 下载 / 删除后同时刷新文件列表与存储状态。 */
async function reloadFiles() {
  const org = current.value;
  if (!org) return;
  actionError.value = '';
  try {
    const [filesValue, storageValue] = await Promise.all([
      bridge.teamworkFiles(org.id),
      bridge.teamworkStorage(org.id),
    ]);
    if (current.value?.id !== org.id) return;
    files.value = Array.isArray(filesValue) ? filesValue : [];
    storage.value = storageValue;
  } catch (value) {
    if (current.value?.id === org.id) actionError.value = errorText(value);
  }
}

function addExperiment() {
  if (!canWrite.value) return;
  tab.value = 'records';
  void nextTick(() => records.value?.startCreate());
}

function addTodo() {
  if (!canWrite.value) return;
  tab.value = 'todos';
  creatingTodo.value = true;
}

function openRecord(id: string) {
  tab.value = 'records';
  if (id) void nextTick(() => records.value?.select(id));
}

void boot();
</script>

<template>
  <div class="tw-page">
    <header class="page-header tw-head">
      <div class="page-header-copy">
        <div v-if="screen === 'detail' && current" class="tw-crumb">
          <UiButton
            variant="secondary"
            class="tw-team-back"
            title="返回团队列表"
            @click="backToList"
          >
            <ArrowLeft :size="15" />
            <span>全部团队</span>
          </UiButton>
          <span>/</span>
          <span>{{ current.name }}</span>
          <template v-if="tab === 'overview' && project">
            <span>/</span>
            <span>{{ project.members.length }} 人</span>
            <span>·</span>
            <span>指导教师 {{ project.advisor || '未填写' }}</span>
          </template>
          <template v-else-if="heading">
            <span>/</span>
            <b>{{ heading }}</b>
          </template>
        </div>
        <div v-else class="tw-crumb"><span>Team Work</span></div>
        <h1>
          {{
            screen === 'detail' && current
              ? project
                ? tab === 'overview'
                  ? project.name
                  : heading
                : current.name
              : 'Team Work'
          }}
        </h1>
      </div>
      <div v-if="screen === 'detail' && state === 'ready'" class="page-header-actions">
        <template v-if="tab === 'overview'">
          <UiButton><Download :size="14" /><span>导出项目</span></UiButton>
          <UiButton v-if="canWrite" variant="primary" @click="addExperiment">
            <Plus :size="14" /><span>新建实验</span>
          </UiButton>
        </template>
        <template v-else-if="tab === 'records'">
          <UiButton v-if="canWrite" variant="primary" @click="addExperiment">
            <Plus :size="14" /><span>新建实验</span>
          </UiButton>
        </template>
        <template v-else-if="tab === 'todos'">
          <UiButton v-if="canWrite" variant="primary" @click="addTodo">
            <Plus :size="14" /><span>新建待办</span>
          </UiButton>
        </template>
        <template v-else>
          <UiButton v-if="canWrite" variant="primary" @click="filesPanel?.upload()">
            <Plus :size="14" /><span>上传</span>
          </UiButton>
        </template>
      </div>
    </header>

    <div v-if="screen === 'loading'" class="tw-state">
      <LoaderCircle :size="18" class="spinning" />
      <p>正在加载团队数据…</p>
    </div>

    <div v-else-if="screen === 'error'" class="tw-state">
      <p class="tw-state-title">无法读取团队数据</p>
      <p class="tw-state-text">{{ error }}</p>
      <UiButton @click="boot"><RefreshCw :size="14" /><span>重试</span></UiButton>
    </div>

    <TeamChooser
      v-else-if="screen === 'chooser'"
      :organizations="organizations"
      @select="enter"
      @create="openCreate"
    />

    <template v-else-if="screen === 'detail'">
      <div v-if="state === 'loading'" class="tw-state">
        <LoaderCircle :size="18" class="spinning" />
        <p>正在加载团队数据…</p>
      </div>

      <div v-else-if="state === 'error'" class="tw-state">
        <p class="tw-state-title">无法读取团队数据</p>
        <p class="tw-state-text">{{ error }}</p>
        <UiButton @click="retryDetail"><RefreshCw :size="14" /><span>重试</span></UiButton>
      </div>

      <div v-else-if="state === 'empty'" class="tw-state">
        <p class="tw-state-title">{{ emptyText }}</p>
        <UiButton @click="backToList"><span>返回团队列表</span></UiButton>
      </div>

      <template v-else-if="state === 'ready' && project">
        <p v-if="actionError" class="tw-alert">
          <span>{{ actionError }}</span>
          <button type="button" @click="actionError = ''">关闭</button>
        </p>
        <p v-if="notice" class="tw-alert ok">
          <span>{{ notice }}</span>
          <button type="button" @click="notice = ''">关闭</button>
        </p>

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
            :is-leader="isLeader"
            @open-record="openRecord"
            @open-todos="tab = 'todos'"
            @open-files="tab = 'files'"
            @open-members="tab = 'members'"
          />
          <TeamRecords
            v-else-if="tab === 'records'"
            ref="records"
            v-model:experiments="experiments"
            :org-id="current?.id ?? ''"
            :can-write="canWrite"
            @refresh="reloadExperiments"
          />
          <TeamTodos
            v-else-if="tab === 'todos'"
            v-model:todos="todos"
            v-model:creating="creatingTodo"
            :org-id="current?.id ?? ''"
            :can-write="canWrite"
            @refresh="reloadTodos"
          />
          <TeamMembersPanel
            v-else-if="tab === 'members' && current"
            :org-id="current.id"
            :is-leader="isLeader"
            @changed="reloadProject"
            @dissolve="dissolve"
          />
          <TeamFiles
            v-else-if="storage"
            ref="filesPanel"
            v-model:files="files"
            :storage="storage"
            :org-id="current?.id ?? ''"
            :can-write="canWrite"
            :is-leader="isLeader"
            @refresh="reloadFiles"
            @error="actionError = $event"
            @notice="notice = $event"
          />
        </div>
      </template>
    </template>

    <TeamCreateDialog
      :open="createOpen"
      :busy="creating"
      :error="createError"
      @close="createOpen = false"
      @submit="createOrg"
    />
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
.tw-crumb {
  display: flex;
  align-items: center;
  gap: 6px;
  margin-bottom: 6px;
  color: var(--text-tertiary);
  font-size: 12px;
}
.tw-crumb b {
  color: var(--text-secondary);
  font-weight: 500;
}
/* 与内容左边缘对齐：抵消按钮自身的水平内边距，点击区域仍由 UiButton 提供。 */
.tw-team-back {
  margin-left: -12px;
}
.tw-state {
  flex: 1;
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 10px;
  color: var(--text-tertiary);
  font-size: 13px;
  text-align: center;
}
.tw-state-title {
  color: var(--text);
  font-size: 14px;
  font-weight: 500;
}
.tw-state-text {
  max-width: 460px;
  line-height: 1.7;
}
.tw-alert {
  display: flex;
  align-items: center;
  gap: 10px;
  margin-top: 14px;
  padding: 8px 10px;
  border-radius: var(--radius-sm);
  background: var(--danger-soft);
  color: var(--danger);
  font-size: 12px;
}
.tw-alert span {
  flex: 1;
  min-width: 0;
}
.tw-alert button {
  border: 0;
  background: transparent;
  color: inherit;
  font-size: 12px;
}
.tw-alert.ok {
  background: var(--success-soft);
  color: var(--success-text);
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
