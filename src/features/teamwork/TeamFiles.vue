<script setup lang="ts">
import { computed, onMounted, ref } from 'vue';
import { ask, open } from '@tauri-apps/plugin-dialog';
import { Download, LoaderCircle, Search, Trash2, Upload } from 'lucide-vue-next';
import type { TeamFile, TeamStorage } from '../../types';
import UiButton from '../../components/ui/UiButton.vue';
import { bridge } from '../../shared/bridge';
import {
  canDownload,
  errorText,
  fileKind,
  fileLabel,
  formatSize,
  uploadExtensionAllowed,
  type FileKind,
} from './format';

/**
 * 文件：一行存储说明 + 搜索与类型 chip + 表格。上传与下载都经 ApiHub 代理，
 * 组员不需要自己的思源会话；组长可在页面顶部把思源网盘授权给服务端。
 */
const files = defineModel<TeamFile[]>('files', { required: true });
const props = defineProps<{
  storage: TeamStorage;
  orgId: string;
  canWrite: boolean;
  isLeader: boolean;
}>();
const emit = defineEmits<{ refresh: []; error: [message: string]; notice: [message: string] }>();

const query = ref('');
const kind = ref<'all' | FileKind>('all');
const uploading = ref(false);
const binding = ref(false);
const checking = ref(false);
const autoBinding = ref(false);
const downloading = ref('');
const deleting = ref('');
const busy = computed(
  () =>
    uploading.value ||
    binding.value ||
    checking.value ||
    autoBinding.value ||
    !!downloading.value ||
    !!deleting.value,
);

const status = computed(() => props.storage.leaderToken);
const statusText = computed(() => {
  if (status.value === 'active') {
    return props.storage.expiresAt ? `会话有效，${props.storage.expiresAt} 到期` : '会话有效';
  }
  if (status.value === 'expired') return '会话已失效，需要组长重新授权';
  return '尚未授权';
});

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
/** 选文件 → 上传 → 用接口返回的新文件项刷新列表。 */
async function upload() {
  if (!props.canWrite || busy.value || !props.orgId) return;
  const path = await open({ multiple: false, directory: false, title: '上传到团队文件' });
  if (!path) return;
  const name = path.split(/[\\/]/).pop() ?? '';
  // 大小在后端用文件的真实 metadata 校验，这里先拦掉明显的错误类型。
  if (!uploadExtensionAllowed(name)) {
    emit('error', `不支持上传此类型的文件：${name}`);
    return;
  }
  uploading.value = true;
  try {
    const created = await bridge.teamworkUploadFile(props.orgId, path);
    if (created?.id) {
      files.value = [created, ...files.value.filter((item) => item.id !== created.id)];
    }
    emit('notice', `已上传 ${name}`);
    emit('refresh');
  } catch (value) {
    emit('error', errorText(value));
  } finally {
    uploading.value = false;
  }
}

async function download(item: TeamFile) {
  if (!canDownload(item) || busy.value) return;
  downloading.value = item.id;
  try {
    const result = await bridge.teamworkDownloadFile(props.orgId, item.id, item.name);
    emit('notice', `已保存到 ${result.path}`);
  } catch (value) {
    emit('error', errorText(value));
  } finally {
    downloading.value = '';
  }
}

async function remove(item: TeamFile) {
  if (!props.canWrite || busy.value) return;
  const confirmed = await ask(
    `删除「${item.name}」？文件索引会被移除，思源网盘中的原文件不会自动清理。`,
    {
      title: '删除团队文件',
      kind: 'warning',
      okLabel: '删除',
      cancelLabel: '取消',
    },
  );
  if (!confirmed) return;
  deleting.value = item.id;
  try {
    await bridge.teamworkDeleteFile(props.orgId, item.id);
    files.value = files.value.filter((entry) => entry.id !== item.id);
    emit('notice', `已删除 ${item.name}`);
    emit('refresh');
  } catch (value) {
    emit('error', errorText(value));
  } finally {
    deleting.value = '';
  }
}

/** 任一成员都能让服务端立即校验组长会话，结果直接反馈。 */
async function checkConnection() {
  if (busy.value || !props.orgId) return;
  checking.value = true;
  try {
    const result = await bridge.teamworkCheckStorage(props.orgId);
    if (result.status === 'active') {
      emit('notice', '连接正常，组长会话有效');
    } else if (result.status === 'expired') {
      emit('error', '组长会话已失效，需要组长重新授权');
    } else {
      emit('error', '尚未授权思源网盘');
    }
    emit('refresh');
  } catch (value) {
    emit('error', errorText(value));
  } finally {
    checking.value = false;
  }
}

/** 组长把当前账号的思源会话交给服务端；cookie 不经过页面。 */
async function bindStorage() {
  if (!props.isLeader || busy.value) return;
  binding.value = true;
  try {
    const result = await bridge.teamworkBindStorage(props.orgId);
    emit(
      'notice',
      result.status === 'active' ? '授权成功，会话有效' : '授权成功，但思源拒绝了这个会话',
    );
    emit('refresh');
  } catch (value) {
    emit('error', errorText(value));
  } finally {
    binding.value = false;
  }
}

/**
 * 进入文件页时如果组长会话不是有效状态，就在后台用账号保存的密码自动续期
 * 思源登录并重新绑定一次。失败保持原状态，不弹错误，用户仍可手动授权。
 */
onMounted(async () => {
  if (!props.isLeader || !props.orgId || props.storage.leaderToken === 'active') return;
  autoBinding.value = true;
  try {
    await bridge.teamworkBindStorage(props.orgId);
    emit('refresh');
  } catch {
    /* 自动重绑失败不打扰；状态维持原样，等用户手动授权或测试连接 */
  } finally {
    autoBinding.value = false;
  }
});

defineExpose({ upload });
</script>

<template>
  <div class="tw-scroll">
    <div class="tw-storage">
      <span>思源学堂网盘</span><span class="sep"></span>
      <span class="tw-token" :class="status">
        <span class="tw-token-dot" aria-hidden="true"></span>
        <span>{{ statusText }}</span>
      </span>
      <span class="sep"></span>
      <span>{{ storage.fileCount }} 个文件 · {{ formatSize(storage.totalBytes) }}</span>
      <span class="tw-storage-actions">
        <UiButton size="sm" :disabled="busy" @click="checkConnection">
          <LoaderCircle v-if="checking" :size="13" class="spinning" />
          <span>{{ checking ? '测试中…' : '测试连接' }}</span>
        </UiButton>
        <UiButton v-if="isLeader" size="sm" :disabled="busy" @click="bindStorage">
          <LoaderCircle v-if="binding" :size="13" class="spinning" />
          <span>{{ binding ? '授权中…' : '授权思源网盘' }}</span>
        </UiButton>
      </span>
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
      <UiButton v-if="canWrite" size="sm" variant="primary" :disabled="busy" @click="upload">
        <LoaderCircle v-if="uploading" :size="13" class="spinning" />
        <Upload v-else :size="13" />
        <span>{{ uploading ? '上传中…' : '上传' }}</span>
      </UiButton>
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
            <button
              type="button"
              class="tw-act"
              :disabled="!canDownload(item) || busy"
              :title="canDownload(item) ? `下载 ${item.name}` : '该文件未托管在思源网盘'"
              @click="download(item)"
            >
              <LoaderCircle v-if="downloading === item.id" :size="12" class="spinning" />
              <Download v-else :size="12" />
              <span>下载</span>
            </button>
            <button
              v-if="canWrite"
              type="button"
              class="tw-act danger"
              :disabled="busy"
              :title="`删除 ${item.name}`"
              @click="remove(item)"
            >
              <LoaderCircle v-if="deleting === item.id" :size="12" class="spinning" />
              <Trash2 v-else :size="12" />
              <span>删除</span>
            </button>
          </td>
        </tr>
      </tbody>
    </table>
    <p v-if="!visible.length" class="tw-empty">没有匹配的文件。</p>
    <div class="tw-foot">
      <span>显示 {{ visible.length }} / {{ storage.fileCount }} 个文件</span>
      <span class="grow"></span>
      <span v-if="storage.lastSyncAt">最近同步 {{ storage.lastSyncAt.slice(5) }}</span>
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
.tw-token {
  display: inline-flex;
  align-items: center;
  gap: 6px;
}
.tw-token-dot {
  width: 7px;
  height: 7px;
  border-radius: 50%;
  background: var(--text-tertiary);
}
.tw-token.active {
  color: var(--success-text);
}
.tw-token.active .tw-token-dot {
  background: var(--success);
}
.tw-token.expired {
  color: var(--danger);
}
.tw-token.expired .tw-token-dot {
  background: var(--danger);
}
.tw-token.missing {
  color: var(--text-tertiary);
}
.tw-token.missing .tw-token-dot {
  background: var(--text-tertiary);
}
.tw-storage-actions {
  display: flex;
  align-items: center;
  gap: 8px;
  margin-left: auto;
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
  width: 140px;
  color: var(--text-tertiary);
  text-align: right;
  white-space: nowrap;
}
.tw-act {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  padding: 0;
  border: 0;
  background: transparent;
  color: var(--text-secondary);
  font-size: 12.5px;
}
.tw-act + .tw-act {
  margin-left: 10px;
}
.tw-act:hover:not(:disabled) {
  color: var(--accent-text);
}
.tw-act.danger:hover:not(:disabled) {
  color: var(--danger);
}
.tw-act:disabled {
  color: var(--text-tertiary);
  cursor: default;
}
.tw-act:focus-visible {
  outline: none;
  box-shadow: var(--focus-ring);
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
