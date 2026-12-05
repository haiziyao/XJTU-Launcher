<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue';
import { ask, open } from '@tauri-apps/plugin-dialog';
import {
  ChevronLeft,
  ChevronRight,
  Download,
  ExternalLink,
  FileArchive,
  FileAudio,
  FileImage,
  FileSpreadsheet,
  FileText,
  FileVideo,
  Folder,
  FolderPlus,
  HardDrive,
  LoaderCircle,
  Pencil,
  RefreshCw,
  Trash2,
  Upload,
  X,
} from 'lucide-vue-next';
import { bridge } from '../../shared/bridge';
import type {
  LmsDriveFileInfo,
  LmsDriveItem,
  LmsDriveKind,
  LmsDriveReference,
  LmsDriveStorage,
  LmsDriveWebdavStatus,
} from '../../types';
import PageHeader from '../../components/ui/PageHeader.vue';
import DataTable, { type DataColumn } from '../../components/ui/DataTable.vue';
import FilterBar from '../../components/ui/FilterBar.vue';
import MenuSelect from '../../components/ui/MenuSelect.vue';
import SettingsDialog from '../../components/ui/SettingsDialog.vue';
import UiButton from '../../components/ui/UiButton.vue';
import UiIconButton from '../../components/ui/UiIconButton.vue';
import UiSwitch from '../../components/ui/UiSwitch.vue';
import InlineAlert from '../../components/ui/InlineAlert.vue';
import EmptyState from '../../components/ui/EmptyState.vue';
import SettingGroup from '../../components/ui/SettingGroup.vue';
import SettingRow from '../../components/ui/SettingRow.vue';
import StatusBadge from '../../components/ui/StatusBadge.vue';
import Skeleton from '../../components/ui/Skeleton.vue';
import MoreMenu, { type MoreItem } from '../../components/ui/MoreMenu.vue';
import {
  MAX_UPLOAD,
  chunkBase,
  chunkCount,
  errorText,
  fileStem,
  formatDateTime,
  formatSize,
  kindOf,
  uploadExtensionAllowed,
  uploadLimitFor,
} from './format';

const props = defineProps<{
  sidebarVisible: boolean;
  savingPlugin: boolean;
}>();
const emit = defineEmits<{
  'toggle-sidebar': [];
  'disable-plugin': [];
}>();

interface PendingUpload extends LmsDriveFileInfo {
  /** 从 Finder 拖入时，WebView 拿不到磁盘路径，只能暂存 File 内容。 */
  file?: File;
}

/** HTML5 拖拽走 IPC 传字节，限制在 100 MB；大文件请用「上传」按钮（走路径与分片）。 */
const DRAG_UPLOAD_LIMIT = 100 * 1024 ** 2;

interface Crumb {
  id: number | null;
  name: string;
}

const PAGE_SIZE = 50;
const columns: DataColumn[] = [
  { key: 'name', label: '资源名' },
  { key: 'createdAt', label: '上传时间', width: '140px' },
  { key: 'size', label: '大小', align: 'right', width: '92px' },
  { key: 'references', label: '关联', align: 'center', width: '70px' },
  { key: 'actions', label: '', align: 'right', width: '116px' },
];
const kindOptions = [
  { value: 'all', label: '全部类型' },
  { value: 'document', label: '文档' },
  { value: 'image', label: '图片' },
  { value: 'video', label: '视频' },
  { value: 'audio', label: '音频' },
  { value: 'other', label: '其他' },
];
const sortOptions = [
  { value: 'created_at:desc', label: '上传时间（新到旧）' },
  { value: 'created_at:asc', label: '上传时间（旧到新）' },
  { value: 'name:asc', label: '名称 A→Z' },
  { value: 'size:desc', label: '大小（大→小）' },
];
const rowActions: MoreItem[] = [
  { id: 'open', label: '打开', icon: ExternalLink },
  { id: 'rename', label: '重命名', icon: Pencil },
  { id: 'delete', label: '删除', icon: Trash2, danger: true },
];
const REFERENCE_KINDS: Record<string, string> = {
  homework: '作业',
  assignment: '作业',
  exam: '考试',
  bulletin: '公告',
  announcement: '公告',
  material: '资料',
  resource: '资料',
  courseware: '课件',
  forum: '讨论',
  discussion: '讨论',
  live: '直播',
};

const crumbs = ref<Crumb[]>([{ id: null, name: '全部文件' }]);
const items = ref<LmsDriveItem[]>([]);
const total = ref(0);
const page = ref(1);
const loading = ref(false);
const error = ref('');
const notice = ref('');
const selected = ref<(string | number)[]>([]);
const storage = ref<LmsDriveStorage | null>(null);
const downloading = ref<number[]>([]);
const batchBusy = ref(false);
const dragging = ref(false);

const query = ref('');
const kind = ref('all');
const sort = ref('created_at:desc');

const newFolderOpen = ref(false);
const newFolderName = ref('');
const newFolderError = ref('');
const folderBusy = ref(false);

const renameOpen = ref(false);
const renameTarget = ref<LmsDriveItem | null>(null);
const renameValue = ref('');
const renameError = ref('');
const renameBusy = ref(false);

const uploadOpen = ref(false);
const pendingUploads = ref<PendingUpload[]>([]);
const uploadSkipped = ref<string[]>([]);
const uploading = ref(false);
const uploadCancelled = ref(false);
const uploadProgress = ref({ index: 0, total: 0, name: '' });

const webdavOpen = ref(false);
const webdav = ref<LmsDriveWebdavStatus | null>(null);
const webdavBusy = ref(false);
const webdavError = ref('');
let webdavTimer = 0;

const referenceTarget = ref<LmsDriveItem | null>(null);
const references = ref<LmsDriveReference[]>([]);
const referenceLoading = ref(false);
const referenceError = ref('');

const parentId = computed(() => crumbs.value[crumbs.value.length - 1]?.id ?? null);
const pages = computed(() => Math.max(1, Math.ceil(total.value / PAGE_SIZE)));
const selectedIds = computed(() => selected.value.map(Number));
const selectedItems = computed(() =>
  items.value.filter((item) => selectedIds.value.includes(item.id)),
);
const busy = computed(
  () =>
    uploading.value ||
    downloading.value.length > 0 ||
    folderBusy.value ||
    renameBusy.value ||
    batchBusy.value,
);
const storageText = computed(() => {
  const used = storage.value?.used;
  return typeof used === 'number' ? `已用 ${formatSize(used)}` : '';
});
const progressText = computed(() => {
  const { index, total: count, name } = uploadProgress.value;
  return count ? `正在上传 ${index}/${count}：${name}` : '';
});

function itemOf(row: Record<string, unknown>): LmsDriveItem {
  return row as unknown as LmsDriveItem;
}

/** 合并后的行，以及页面上残留的 `.partNNN.tar` / `.manifest.txt` 原始行。 */
function isChunk(item: LmsDriveItem): boolean {
  return item.kind === 'chunked' || chunkBase(item.name) !== null;
}

function actionsFor(item: LmsDriveItem): MoreItem[] {
  const chunked = isChunk(item);
  return rowActions.map((action) =>
    action.id === 'open'
      ? { ...action, label: chunked ? '下载' : '打开' }
      : action.id === 'rename'
        ? { ...action, disabled: chunked }
        : action,
  );
}

function kindIcon(value: LmsDriveKind | string) {
  switch (value) {
    case 'folder':
      return Folder;
    case 'chunked':
      return FileArchive;
    case 'image':
      return FileImage;
    case 'video':
      return FileVideo;
    case 'audio':
      return FileAudio;
    case 'archive':
      return FileArchive;
    case 'sheet':
      return FileSpreadsheet;
    default:
      return FileText;
  }
}

function referenceKind(value: string): string {
  return REFERENCE_KINDS[value] ?? '引用';
}

let noticeTimer = 0;
function showNotice(message: string) {
  notice.value = message;
  window.clearTimeout(noticeTimer);
  noticeTimer = window.setTimeout(() => (notice.value = ''), 5000);
}

async function load(resetSelection = true) {
  loading.value = true;
  error.value = '';
  try {
    const [sortPredicate, direction] = sort.value.split(':');
    const result = await bridge.lmsDriveList({
      parentId: parentId.value,
      keyword: query.value.trim() || null,
      kind: kind.value,
      page: page.value,
      pageSize: PAGE_SIZE,
      sort: sortPredicate,
      reverse: direction === 'desc',
    });
    items.value = result.items;
    total.value = result.total;
    page.value = result.page;
    if (resetSelection) selected.value = [];
    else
      selected.value = selected.value.filter((id) => result.items.some((item) => item.id === id));
  } catch (reason) {
    error.value = errorText(reason);
    items.value = [];
    total.value = 0;
  } finally {
    loading.value = false;
  }
}

async function loadStorage() {
  try {
    storage.value = await bridge.lmsDriveStorage();
  } catch {
    // 容量是次要信息；列表本身就足以说明会话是否可用。
    storage.value = null;
  }
}

async function refreshAll() {
  await Promise.all([load(!loading.value), loadStorage()]);
}

let loadTimer = 0;
function scheduleLoad(delay = 0) {
  window.clearTimeout(loadTimer);
  loadTimer = window.setTimeout(() => void load(), delay);
}

let queryTimer = 0;
let skipQueryWatch = false;
watch(query, () => {
  if (skipQueryWatch) {
    skipQueryWatch = false;
    return;
  }
  window.clearTimeout(queryTimer);
  queryTimer = window.setTimeout(() => {
    page.value = 1;
    void load();
  }, 300);
});
watch([kind, sort], () => {
  page.value = 1;
  scheduleLoad();
});

function clearQuery() {
  if (query.value) skipQueryWatch = true;
  query.value = '';
}

function clearFilters() {
  clearQuery();
  kind.value = 'all';
  page.value = 1;
  scheduleLoad();
}

function turnPage(delta: number) {
  const next = Math.min(pages.value, Math.max(1, page.value + delta));
  if (next === page.value) return;
  page.value = next;
  void load();
}

async function enterFolder(item: LmsDriveItem) {
  if (!item.isFolder) return;
  crumbs.value = [...crumbs.value, { id: item.id, name: item.name }];
  page.value = 1;
  selected.value = [];
  clearQuery();
  await load();
}

async function goCrumb(index: number) {
  if (index >= crumbs.value.length - 1) return;
  crumbs.value = crumbs.value.slice(0, index + 1);
  page.value = 1;
  selected.value = [];
  clearQuery();
  await load();
}

async function openItem(item: LmsDriveItem) {
  if (item.isFolder) {
    await enterFolder(item);
    return;
  }
  if (busy.value) return;
  // 分片文件没有可直接预览的远端对象；点击即合并下载。
  if (isChunk(item)) {
    await download(item);
    return;
  }
  try {
    await bridge.lmsOpenFile(item.id);
  } catch (reason) {
    error.value = errorText(reason);
  }
}

async function download(item: LmsDriveItem) {
  if (item.isFolder || downloading.value.includes(item.id)) return;
  downloading.value = [...downloading.value, item.id];
  try {
    const result = await bridge.lmsDriveDownload(
      item.id,
      item.name,
      item.kind === 'chunked',
      item.parentId ?? parentId.value,
    );
    showNotice(`已保存到 ${result.path}`);
  } catch (reason) {
    error.value = errorText(reason);
  } finally {
    downloading.value = downloading.value.filter((id) => id !== item.id);
  }
}

async function openReferences(item: LmsDriveItem) {
  referenceTarget.value = item;
  references.value = [];
  referenceError.value = '';
  referenceLoading.value = true;
  try {
    const result = await bridge.lmsDriveReferences(item.id);
    references.value = result.items;
  } catch (reason) {
    referenceError.value = errorText(reason);
  } finally {
    referenceLoading.value = false;
  }
}

function closeReferences() {
  referenceTarget.value = null;
  references.value = [];
  referenceError.value = '';
}

async function openReference(reference: LmsDriveReference) {
  const url =
    reference.url ||
    (reference.courseId ? `https://lms.xjtu.edu.cn/course/${reference.courseId}` : '');
  if (!url) return;
  try {
    await bridge.openUrl(url);
  } catch (reason) {
    referenceError.value = errorText(reason);
  }
}

function openNewFolder() {
  newFolderName.value = '';
  newFolderError.value = '';
  newFolderOpen.value = true;
}

function closeNewFolder() {
  if (folderBusy.value) return;
  newFolderOpen.value = false;
}

async function submitNewFolder() {
  if (folderBusy.value) return;
  const name = newFolderName.value.trim();
  if (!name) {
    newFolderError.value = '请填写文件夹名称';
    return;
  }
  folderBusy.value = true;
  newFolderError.value = '';
  try {
    await bridge.lmsDriveCreateFolder(parentId.value, name);
    newFolderOpen.value = false;
    showNotice(`已新建文件夹「${name}」`);
    await refreshAll();
  } catch (reason) {
    newFolderError.value = errorText(reason);
  } finally {
    folderBusy.value = false;
  }
}

function openRename(item: LmsDriveItem) {
  if (isChunk(item)) {
    error.value = '分片文件暂不支持重命名，请下载后重新上传';
    return;
  }
  renameTarget.value = item;
  // Folders may legitimately contain dots, so only files give up an
  // extension for the server to append again.
  renameValue.value = item.isFolder ? item.name : fileStem(item.name);
  renameError.value = '';
  renameOpen.value = true;
}

function closeRename() {
  if (renameBusy.value) return;
  renameOpen.value = false;
  renameTarget.value = null;
}

async function submitRename() {
  if (renameBusy.value || !renameTarget.value) return;
  const name = renameValue.value.trim();
  if (!name) {
    renameError.value = '请填写名称';
    return;
  }
  renameBusy.value = true;
  renameError.value = '';
  try {
    await bridge.lmsDriveRename(renameTarget.value.id, name, isChunk(renameTarget.value));
    renameOpen.value = false;
    renameTarget.value = null;
    showNotice('已重命名');
    await refreshAll();
  } catch (reason) {
    renameError.value = errorText(reason);
  } finally {
    renameBusy.value = false;
  }
}

async function removeItem(item: LmsDriveItem) {
  if (busy.value) return;
  const details = [
    item.isFolder ? '文件夹内的内容也会一并删除。' : '',
    item.references ? `该文件被 ${item.references} 处作业或公告引用，删除后这些引用会失效。` : '',
  ]
    .filter(Boolean)
    .join('');
  const confirmed = await ask(`删除「${item.name}」？${details}`, {
    title: '删除资源',
    kind: 'warning',
    okLabel: '删除',
    cancelLabel: '取消',
  });
  if (!confirmed) return;
  try {
    await bridge.lmsDriveDelete(
      item.id,
      item.kind === 'chunked',
      item.parentId ?? parentId.value,
      item.name,
    );
    showNotice(`已删除「${item.name}」`);
    await refreshAll();
  } catch (reason) {
    error.value = errorText(reason);
  }
}

async function removeSelected() {
  if (busy.value || !selectedItems.value.length) return;
  const targets = [...selectedItems.value];
  const folders = targets.filter((item) => item.isFolder).length;
  const referenced = targets.reduce((sum, item) => sum + (item.references ?? 0), 0);
  const details = [
    folders ? `其中 ${folders} 个文件夹的内容会一并删除。` : '',
    referenced ? `这些文件被 ${referenced} 处作业或公告引用，删除后引用会失效。` : '',
  ]
    .filter(Boolean)
    .join('');
  const confirmed = await ask(`删除选中的 ${targets.length} 项？${details}`, {
    title: '批量删除',
    kind: 'warning',
    okLabel: '删除',
    cancelLabel: '取消',
  });
  if (!confirmed) return;
  batchBusy.value = true;
  let deleted = 0;
  let failure = '';
  for (const item of targets) {
    try {
      await bridge.lmsDriveDelete(
        item.id,
        item.kind === 'chunked',
        item.parentId ?? parentId.value,
        item.name,
      );
      deleted += 1;
    } catch (reason) {
      failure = `${item.name}：${errorText(reason)}`;
      break;
    }
  }
  batchBusy.value = false;
  selected.value = [];
  if (failure) {
    error.value = deleted ? `已删除 ${deleted} 项；${failure}` : failure;
  } else {
    showNotice(`已删除 ${deleted} 项`);
  }
  await refreshAll();
}

function rowAction(row: Record<string, unknown>, action: string) {
  const item = itemOf(row);
  if (action === 'open') void openItem(item);
  else if (action === 'rename') openRename(item);
  else if (action === 'delete') void removeItem(item);
}

async function prepareUploads(paths: string[]) {
  const accepted: LmsDriveFileInfo[] = [];
  const skipped: string[] = [];
  for (const path of paths) {
    try {
      const info = await bridge.lmsDriveProbe(path);
      if (!uploadExtensionAllowed(info.name)) {
        skipped.push(`${info.name}：不支持此类型`);
        continue;
      }
      if (info.size > MAX_UPLOAD) {
        skipped.push(`${info.name}：超过 2 GB`);
        continue;
      }
      const limit = uploadLimitFor(info.name);
      if (limit !== null && info.size > limit) {
        skipped.push(`${info.name}：超过 ${formatSize(limit)}`);
        continue;
      }
      if (info.size <= 0) {
        skipped.push(`${info.name}：空文件`);
        continue;
      }
      accepted.push(info);
    } catch (reason) {
      skipped.push(errorText(reason));
    }
  }
  pendingUploads.value = accepted;
  uploadSkipped.value = skipped;
  if (accepted.length) {
    uploadOpen.value = true;
  } else if (skipped.length) {
    error.value = skipped.join('；');
  }
}

async function pickUploads() {
  if (busy.value) return;
  const picked = await open({
    multiple: true,
    directory: false,
    title: '上传到思源网盘',
  });
  const paths = (Array.isArray(picked) ? picked : picked ? [picked] : []).filter(
    (path): path is string => typeof path === 'string' && path.length > 0,
  );
  if (!paths.length) return;
  await prepareUploads(paths);
}

let dragDepth = 0;
function dragEnter() {
  dragDepth += 1;
  dragging.value = true;
}
function dragOver() {
  dragging.value = true;
}
function dragLeave() {
  dragDepth = Math.max(0, dragDepth - 1);
  if (!dragDepth) dragging.value = false;
}
function dropUploads(event: DragEvent) {
  dragDepth = 0;
  dragging.value = false;
  if (busy.value) return;
  const files = [...(event.dataTransfer?.files ?? [])];
  if (!files.length) return;
  const accepted: PendingUpload[] = [];
  const skipped: string[] = [];
  for (const file of files) {
    if (!uploadExtensionAllowed(file.name)) {
      skipped.push(`${file.name}：不支持此类型`);
      continue;
    }
    if (file.size > DRAG_UPLOAD_LIMIT) {
      skipped.push(`${file.name}：拖拽上传最大 100 MB，更大的文件请点击「上传」选择`);
      continue;
    }
    const limit = uploadLimitFor(file.name);
    if (limit !== null && file.size > limit) {
      skipped.push(`${file.name}：超过 ${formatSize(limit)}`);
      continue;
    }
    if (file.size <= 0) {
      skipped.push(`${file.name}：空文件`);
      continue;
    }
    accepted.push({
      path: '',
      name: file.name,
      size: file.size,
      extension: file.name.slice(file.name.lastIndexOf('.') + 1).toLowerCase(),
      kind: kindOf(file.name),
      chunked: false,
      chunks: 1,
      file,
    });
  }
  pendingUploads.value = accepted;
  uploadSkipped.value = skipped;
  if (accepted.length) uploadOpen.value = true;
  else if (skipped.length) error.value = skipped.join('；');
}

function readBase64(file: File): Promise<string> {
  return new Promise((resolve, reject) => {
    const reader = new FileReader();
    reader.onload = () => {
      const result = typeof reader.result === 'string' ? reader.result : '';
      resolve(result.slice(result.indexOf(',') + 1));
    };
    reader.onerror = () => reject(new Error('无法读取文件内容'));
    reader.readAsDataURL(file);
  });
}

function closeUpload() {
  if (uploading.value) return;
  uploadOpen.value = false;
  pendingUploads.value = [];
  uploadSkipped.value = [];
}

async function confirmUploads() {
  if (uploading.value || !pendingUploads.value.length) return;
  uploading.value = true;
  uploadCancelled.value = false;
  const queue = [...pendingUploads.value];
  let done = 0;
  let failure = '';
  for (const [index, info] of queue.entries()) {
    if (uploadCancelled.value) break;
    uploadProgress.value = { index: index + 1, total: queue.length, name: info.name };
    try {
      if (info.file) {
        await bridge.lmsDriveUploadData(parentId.value, info.name, await readBase64(info.file));
      } else {
        await bridge.lmsDriveUpload(parentId.value, info.path);
      }
      done += 1;
    } catch (reason) {
      failure = `${info.name}：${errorText(reason)}`;
      break;
    }
  }
  const cancelled = uploadCancelled.value;
  uploading.value = false;
  uploadCancelled.value = false;
  uploadProgress.value = { index: 0, total: 0, name: '' };
  uploadOpen.value = false;
  pendingUploads.value = [];
  uploadSkipped.value = [];
  if (failure) {
    error.value = done ? `已上传 ${done} 个文件；${failure}` : failure;
  } else if (cancelled) {
    showNotice(`已停止上传；已上传 ${done} 个文件`);
  } else {
    showNotice(`已上传 ${done} 个文件`);
  }
  await refreshAll();
}

async function openWebdav() {
  webdavOpen.value = true;
  webdavError.value = '';
  await loadWebdav();
}

async function loadWebdav() {
  try {
    webdav.value = await bridge.lmsDriveWebdavStatus();
    webdavError.value = webdav.value.error ?? '';
  } catch (reason) {
    webdavError.value = errorText(reason);
  }
}

async function toggleWebdav() {
  if (webdavBusy.value) return;
  webdavBusy.value = true;
  webdavError.value = '';
  try {
    webdav.value = webdav.value?.running
      ? await bridge.lmsDriveWebdavStop()
      : await bridge.lmsDriveWebdavStart();
    if (webdav.value.running) showNotice('WebDAV 已启动，索引正在后台刷新');
  } catch (reason) {
    webdavError.value = errorText(reason);
  } finally {
    webdavBusy.value = false;
  }
}

async function refreshIndex() {
  if (webdavBusy.value) return;
  webdavBusy.value = true;
  webdavError.value = '';
  try {
    const result = await bridge.lmsDriveWebdavRefresh();
    await loadWebdav();
    showNotice(`索引已刷新：新增 ${result.added}，移除 ${result.removed}`);
  } catch (reason) {
    webdavError.value = errorText(reason);
  } finally {
    webdavBusy.value = false;
  }
}

async function copyMount() {
  webdavBusy.value = true;
  webdavError.value = '';
  try {
    const mount = await bridge.lmsDriveWebdavMount();
    await navigator.clipboard.writeText(mount.url);
    showNotice('挂载地址已复制，在 Finder「前往 → 连接服务器」粘贴');
  } catch (reason) {
    webdavError.value = errorText(reason);
  } finally {
    webdavBusy.value = false;
  }
}

async function copyPassword() {
  webdavBusy.value = true;
  webdavError.value = '';
  try {
    const mount = await bridge.lmsDriveWebdavMount();
    await navigator.clipboard.writeText(mount.password);
    showNotice('WebDAV 密码已复制');
  } catch (reason) {
    webdavError.value = errorText(reason);
  } finally {
    webdavBusy.value = false;
  }
}

async function requestDisable() {
  const confirmed = await ask(
    '关闭思源网盘插件？侧栏入口会消失，文件不会被删除，可随时在插件中心重新启用。',
    { title: '关闭思源网盘', kind: 'warning', okLabel: '关闭插件', cancelLabel: '取消' },
  );
  if (confirmed) emit('disable-plugin');
}

watch(webdavOpen, (open) => {
  window.clearInterval(webdavTimer);
  if (!open) return;
  webdavTimer = window.setInterval(() => {
    if (!webdavBusy.value) void loadWebdav();
  }, 5000);
});

function closeOnEscape(event: KeyboardEvent) {
  if (event.key === 'Escape') closeReferences();
}

watch(referenceTarget, (target) => {
  if (target) window.addEventListener('keydown', closeOnEscape);
  else window.removeEventListener('keydown', closeOnEscape);
});

onMounted(() => {
  void refreshAll();
});
onBeforeUnmount(() => {
  window.clearInterval(webdavTimer);
  window.clearTimeout(noticeTimer);
  window.clearTimeout(queryTimer);
  window.clearTimeout(loadTimer);
  window.removeEventListener('keydown', closeOnEscape);
});
</script>

<template>
  <section class="desktop-page lms-drive-page">
    <PageHeader title="思源网盘" description="思源学堂个人资源库：浏览、上传与整理">
      <template #actions>
        <UiButton variant="secondary" :disabled="busy" @click="openWebdav">
          <HardDrive :size="14" />
          <span>WebDAV</span>
        </UiButton>
        <UiButton variant="secondary" :disabled="busy" @click="openNewFolder">
          <FolderPlus :size="14" />
          <span>新建文件夹</span>
        </UiButton>
        <UiButton variant="primary" :disabled="busy" @click="pickUploads">
          <LoaderCircle v-if="uploading" :size="14" class="spinning" />
          <Upload v-else :size="14" />
          <span>上传</span>
        </UiButton>
      </template>
    </PageHeader>

    <nav class="drive-crumbs" aria-label="文件夹路径">
      <template v-for="(crumb, index) in crumbs" :key="crumb.id ?? 'root'">
        <button
          type="button"
          class="crumb"
          :class="{ current: index === crumbs.length - 1 }"
          :aria-current="index === crumbs.length - 1 ? 'location' : undefined"
          @click="goCrumb(index)"
        >
          {{ crumb.name }}
        </button>
        <ChevronRight v-if="index < crumbs.length - 1" :size="13" class="crumb-sep" />
      </template>
    </nav>

    <Transition name="drop">
      <InlineAlert v-if="notice" tone="info" title="已完成" dismissible @dismiss="notice = ''">
        {{ notice }}
      </InlineAlert>
    </Transition>
    <InlineAlert v-if="error" tone="error" title="操作失败" dismissible @dismiss="error = ''">
      {{ error }}
      <template #actions>
        <UiButton size="sm" @click="refreshAll">
          <RefreshCw :size="13" />
          <span>重试</span>
        </UiButton>
      </template>
    </InlineAlert>

    <FilterBar
      v-model:query="query"
      placeholder="搜索资源名"
      :active="kind !== 'all'"
      label="搜索资源名"
      @clear="clearFilters"
    >
      <MenuSelect v-model="kind" :options="kindOptions" label="类型" fit />
      <MenuSelect v-model="sort" :options="sortOptions" label="排序" fit />
      <template #actions>
        <span v-if="storageText" class="drive-usage">{{ storageText }}</span>
      </template>
    </FilterBar>

    <div
      class="drive-body"
      :class="{ dragging }"
      @dragenter.prevent="dragEnter"
      @dragover.prevent="dragOver"
      @dragleave.prevent="dragLeave"
      @drop.prevent="dropUploads"
    >
      <div v-if="dragging" class="drive-drop-hint" aria-hidden="true">
        <Upload :size="24" />
        <span>松开即可上传到当前文件夹</span>
      </div>

      <DataTable
        v-if="loading || items.length"
        v-model:selected="selected"
        :columns="columns"
        :rows="items"
        row-key="id"
        selectable
        :loading="loading"
        label="资源列表"
        empty-text="这个文件夹是空的"
        @select="openItem(itemOf($event))"
      >
        <template #cell-name="{ row }">
          <button
            type="button"
            class="drive-name"
            :class="{ folder: itemOf(row).isFolder }"
            :title="itemOf(row).name"
            @click.stop="openItem(itemOf(row))"
          >
            <component :is="kindIcon(itemOf(row).kind)" :size="15" aria-hidden="true" />
            <span>{{ itemOf(row).name }}</span>
            <span v-if="isChunk(itemOf(row))" class="drive-chunk">分片</span>
          </button>
        </template>
        <template #cell-createdAt="{ row }">
          <span class="drive-muted">{{ formatDateTime(itemOf(row).createdAt) }}</span>
        </template>
        <template #cell-size="{ row }">
          <span class="drive-muted">
            {{ itemOf(row).isFolder ? '—' : formatSize(itemOf(row).size) }}
          </span>
        </template>
        <template #cell-references="{ row }">
          <button
            type="button"
            class="drive-reference"
            :disabled="busy || isChunk(itemOf(row))"
            :title="
              isChunk(itemOf(row))
                ? '分片文件暂不显示关联处'
                : `查看「${itemOf(row).name}」的关联处`
            "
            @click.stop="openReferences(itemOf(row))"
          >
            {{ itemOf(row).references ?? '—' }}
          </button>
        </template>
        <template #cell-actions="{ row }">
          <span class="drive-actions" @click.stop>
            <UiIconButton
              v-if="!itemOf(row).isFolder"
              :label="`下载 ${itemOf(row).name}`"
              size="sm"
              :disabled="busy"
              @click="download(itemOf(row))"
            >
              <LoaderCircle
                v-if="downloading.includes(itemOf(row).id)"
                :size="14"
                class="spinning"
              />
              <Download v-else :size="14" />
            </UiIconButton>
            <MoreMenu
              :items="actionsFor(itemOf(row))"
              :disabled="busy"
              :label="`${itemOf(row).name} 的更多操作`"
              @select="rowAction(row, $event)"
            />
          </span>
        </template>
      </DataTable>

      <EmptyState
        v-else-if="!error"
        :icon="Folder"
        title="这个文件夹是空的"
        description="拖入文件，或从上方选择文件上传。"
        compact
      >
        <UiButton variant="primary" size="sm" :disabled="busy" @click="pickUploads">
          <Upload :size="13" />
          <span>上传文件</span>
        </UiButton>
      </EmptyState>

      <div v-if="selected.length" class="drive-batch">
        <span>已选 {{ selected.length }} 项</span>
        <UiButton size="sm" danger :disabled="busy" @click="removeSelected">
          <LoaderCircle v-if="batchBusy" :size="13" class="spinning" />
          <Trash2 v-else :size="13" />
          <span>批量删除</span>
        </UiButton>
        <UiButton size="sm" variant="ghost" :disabled="busy" @click="selected = []">
          取消选择
        </UiButton>
      </div>

      <div class="drive-foot">
        <span>共 {{ total }} 项</span>
        <span class="grow"></span>
        <span>第 {{ page }} / {{ pages }} 页</span>
        <UiButton size="sm" :disabled="loading || page <= 1" @click="turnPage(-1)">
          <ChevronLeft :size="13" />
          <span>上一页</span>
        </UiButton>
        <UiButton size="sm" :disabled="loading || page >= pages" @click="turnPage(1)">
          <span>下一页</span>
          <ChevronRight :size="13" />
        </UiButton>
      </div>
    </div>

    <SettingGroup title="插件">
      <SettingRow title="在侧栏显示" description="关闭后只隐藏侧栏入口，文件操作与 WebDAV 仍然可用">
        <UiSwitch
          :checked="props.sidebarVisible"
          label="在侧栏显示思源网盘"
          :disabled="props.savingPlugin"
          @toggle="emit('toggle-sidebar')"
        />
      </SettingRow>
      <SettingRow title="启用思源网盘" description="关闭后侧栏入口消失，可随时在插件中心重新启用">
        <UiSwitch
          :checked="true"
          label="启用思源网盘"
          :disabled="props.savingPlugin"
          @toggle="requestDisable"
        />
      </SettingRow>
    </SettingGroup>

    <SettingsDialog :open="newFolderOpen" title="新建文件夹" @close="closeNewFolder">
      <InlineAlert v-if="newFolderError" tone="error" title="创建失败">
        {{ newFolderError }}
      </InlineAlert>
      <label class="drive-field">
        <span>文件夹名称</span>
        <input
          v-model="newFolderName"
          class="text-field"
          maxlength="120"
          placeholder="例如 实验资料"
          @keydown.enter.prevent="submitNewFolder"
        />
      </label>
      <template #footer>
        <UiButton :disabled="folderBusy" @click="closeNewFolder">取消</UiButton>
        <UiButton
          variant="primary"
          :disabled="folderBusy || !newFolderName.trim()"
          @click="submitNewFolder"
        >
          <LoaderCircle v-if="folderBusy" :size="13" class="spinning" />
          <span>创建</span>
        </UiButton>
      </template>
    </SettingsDialog>

    <SettingsDialog :open="renameOpen" title="重命名" @close="closeRename">
      <InlineAlert v-if="renameError" tone="error" title="重命名失败">
        {{ renameError }}
      </InlineAlert>
      <label class="drive-field">
        <span>文件主干名</span>
        <input
          v-model="renameValue"
          class="text-field"
          maxlength="120"
          @keydown.enter.prevent="submitRename"
        />
      </label>
      <p v-if="renameTarget && !renameTarget.isFolder" class="drive-hint">
        扩展名会保留，不需要重新输入。
      </p>
      <template #footer>
        <UiButton :disabled="renameBusy" @click="closeRename">取消</UiButton>
        <UiButton
          variant="primary"
          :disabled="renameBusy || !renameValue.trim()"
          @click="submitRename"
        >
          <LoaderCircle v-if="renameBusy" :size="13" class="spinning" />
          <span>保存</span>
        </UiButton>
      </template>
    </SettingsDialog>

    <SettingsDialog :open="webdavOpen" title="挂载到 Finder" @close="webdavOpen = false">
      <InlineAlert v-if="webdavError" tone="warning" title="WebDAV 暂不可用">
        {{ webdavError }}
      </InlineAlert>
      <SettingGroup title="本地网关">
        <SettingRow
          title="启用 WebDAV"
          description="只监听 127.0.0.1，供 Finder 挂载；关闭后端口立即释放"
        >
          <UiSwitch
            :checked="webdav?.running ?? false"
            label="启用 WebDAV"
            :disabled="webdavBusy"
            @toggle="toggleWebdav"
          />
        </SettingRow>
        <SettingRow title="状态">
          <StatusBadge
            :status="webdav?.running ? 'done' : 'neutral'"
            :label="webdav?.running ? '运行中' : '已停止'"
          />
        </SettingRow>
        <SettingRow title="地址">
          <code>{{ webdav?.address ?? '—' }}</code>
        </SettingRow>
        <SettingRow title="用户名">
          <code>{{ webdav?.username ?? 'xjtu' }}</code>
        </SettingRow>
        <SettingRow title="本地索引">
          <span
            >{{ webdav?.nodeCount ?? 0 }} 项 ·
            {{ formatDateTime(webdav?.lastRefresh ?? null) }}</span
          >
        </SettingRow>
      </SettingGroup>
      <p class="drive-hint">
        Finder 里「前往 → 连接服务器」，粘贴复制出来的地址。挂载后可以直接拖文件进去；
        跨文件夹移动只改本地索引，不会重新上传；远端扫描每 5 分钟一次。
      </p>
      <template #footer>
        <UiButton :disabled="webdavBusy" @click="webdavOpen = false">关闭</UiButton>
        <UiButton v-if="webdav?.running" :disabled="webdavBusy" @click="refreshIndex">
          <RefreshCw :size="14" class="spinning" v-if="webdavBusy" />
          <span>刷新索引</span>
        </UiButton>
        <UiButton v-if="webdav?.running" :disabled="webdavBusy" @click="copyMount">
          复制挂载地址
        </UiButton>
        <UiButton v-if="webdav?.running" :disabled="webdavBusy" @click="copyPassword">
          复制密码
        </UiButton>
      </template>
    </SettingsDialog>

    <SettingsDialog :open="uploadOpen" title="上传到思源网盘" wide @close="closeUpload">
      <InlineAlert v-if="uploadSkipped.length" tone="warning" title="以下文件未加入上传">
        {{ uploadSkipped.join('；') }}
      </InlineAlert>
      <ul class="upload-list">
        <li v-for="info in pendingUploads" :key="info.path || info.name">
          <component :is="kindIcon(info.kind)" :size="15" aria-hidden="true" />
          <span class="upload-name" :title="info.path || info.name">{{ info.name }}</span>
          <span class="upload-size">{{ formatSize(info.size) }}</span>
          <span v-if="info.chunked" class="upload-chunk">
            将分片上传，共 {{ info.chunks || chunkCount(info.size) }} 片
          </span>
        </li>
      </ul>
      <p v-if="uploading" class="drive-hint">{{ progressText }}</p>
      <template #footer>
        <UiButton v-if="uploading" :disabled="uploadCancelled" @click="uploadCancelled = true">
          {{ uploadCancelled ? '当前文件完成后停止' : '停止后续上传' }}
        </UiButton>
        <UiButton v-else @click="closeUpload">取消</UiButton>
        <UiButton
          variant="primary"
          :disabled="uploading || !pendingUploads.length"
          @click="confirmUploads"
        >
          <LoaderCircle v-if="uploading" :size="13" class="spinning" />
          <span>{{ uploading ? '上传中…' : '开始上传' }}</span>
        </UiButton>
      </template>
    </SettingsDialog>

    <Teleport to="body">
      <div v-if="referenceTarget" class="drive-drawer-backdrop" @click.self="closeReferences">
        <aside
          class="drive-drawer"
          role="dialog"
          aria-modal="true"
          :aria-label="`${referenceTarget.name} 的关联处`"
        >
          <header class="drive-drawer-head">
            <div>
              <h2>关联处</h2>
              <p>{{ referenceTarget.name }}</p>
            </div>
            <UiIconButton label="关闭关联处" @click="closeReferences">
              <X :size="16" />
            </UiIconButton>
          </header>
          <div class="drive-drawer-body">
            <Skeleton v-if="referenceLoading" :lines="4" label="正在读取关联处" />
            <InlineAlert v-else-if="referenceError" tone="error" title="读取关联失败">
              {{ referenceError }}
            </InlineAlert>
            <EmptyState
              v-else-if="!references.length"
              :icon="FileText"
              title="还没有关联处"
              description="这个文件没有被课程作业或公告引用。"
              compact
            />
            <ul v-else class="reference-list">
              <li v-for="reference in references" :key="reference.id">
                <div class="reference-copy">
                  <strong>{{ reference.title }}</strong>
                  <span>
                    {{ referenceKind(reference.kind) }}
                    <template v-if="reference.courseName"> · {{ reference.courseName }}</template>
                  </span>
                </div>
                <UiButton
                  v-if="reference.url || reference.courseId"
                  size="sm"
                  variant="ghost"
                  @click="openReference(reference)"
                >
                  <ExternalLink :size="13" />
                  <span>打开</span>
                </UiButton>
              </li>
            </ul>
          </div>
        </aside>
      </div>
    </Teleport>
  </section>
</template>

<style scoped>
.lms-drive-page {
  display: flex;
  flex-direction: column;
  min-height: 100%;
}
.drive-crumbs {
  display: flex;
  align-items: center;
  gap: 4px;
  flex-wrap: wrap;
  margin-bottom: 12px;
  color: var(--text-tertiary);
  font-size: 12.5px;
}
.crumb {
  max-width: 240px;
  padding: 2px 4px;
  border: 0;
  border-radius: var(--radius-sm);
  background: transparent;
  color: var(--text-secondary);
  font-size: inherit;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.crumb:hover:not(.current) {
  background: var(--surface-hover);
  color: var(--text);
}
.crumb.current {
  color: var(--text);
  font-weight: 600;
  cursor: default;
}
.crumb:focus-visible {
  outline: none;
  box-shadow: var(--focus-ring);
}
.crumb-sep {
  flex-shrink: 0;
  opacity: 0.6;
}
.drive-usage {
  color: var(--text-tertiary);
  font-size: 11.5px;
  font-variant-numeric: tabular-nums;
}
.drive-body {
  position: relative;
  display: flex;
  flex-direction: column;
  flex: 1;
  min-height: 0;
}
.drive-body.dragging {
  outline: 2px dashed var(--accent);
  outline-offset: 4px;
  border-radius: var(--radius);
}
.drive-drop-hint {
  position: absolute;
  z-index: 3;
  inset: 8px;
  display: grid;
  place-content: center;
  justify-items: center;
  gap: 8px;
  border-radius: var(--radius-lg);
  background: var(--accent-soft);
  color: var(--accent-text);
  font-size: 13px;
  pointer-events: none;
}
.drive-name {
  display: inline-flex;
  align-items: center;
  gap: 8px;
  max-width: 100%;
  min-width: 0;
  padding: 0;
  border: 0;
  background: transparent;
  color: var(--text);
  font: inherit;
  text-align: left;
}
.drive-name span {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.drive-name:hover {
  color: var(--accent-text);
}
.drive-name .drive-chunk {
  flex: none;
  padding: 1px 6px;
  border-radius: var(--radius-full);
  background: var(--surface-subtle);
  color: var(--text-tertiary);
  font-size: 10.5px;
  line-height: 1.5;
}
.drive-name.folder {
  font-weight: 560;
}
.drive-name:focus-visible {
  outline: none;
  box-shadow: var(--focus-ring);
  border-radius: var(--radius-sm);
}
.drive-muted {
  color: var(--text-tertiary);
  font-variant-numeric: tabular-nums;
  white-space: nowrap;
}
.drive-reference {
  min-width: 28px;
  padding: 2px 6px;
  border: 1px solid transparent;
  border-radius: var(--radius-full);
  background: transparent;
  color: var(--text-secondary);
  font: inherit;
  font-variant-numeric: tabular-nums;
}
.drive-reference:hover:not(:disabled) {
  border-color: var(--control-border);
  background: var(--control-bg);
  color: var(--text);
}
.drive-reference:focus-visible {
  outline: none;
  box-shadow: var(--focus-ring);
}
.drive-actions {
  display: inline-flex;
  align-items: center;
  justify-content: flex-end;
  gap: 2px;
}
.drive-batch {
  display: flex;
  align-items: center;
  gap: 8px;
  margin-top: 10px;
  padding: 8px 10px;
  border: 1px solid var(--border);
  border-radius: var(--radius);
  background: var(--surface-subtle);
  color: var(--text-secondary);
  font-size: 12px;
}
.drive-foot {
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 12px 2px 0;
  color: var(--text-tertiary);
  font-size: 11.5px;
  font-variant-numeric: tabular-nums;
}
.drive-foot .grow {
  flex: 1;
}
.drive-field {
  display: grid;
  gap: 6px;
  color: var(--text-secondary);
  font-size: 12px;
}
.drive-hint {
  margin: 0;
  color: var(--text-tertiary);
  font-size: 11.5px;
  line-height: 1.55;
}
.upload-list {
  display: grid;
  gap: 4px;
  max-height: 260px;
  margin: 0;
  padding: 0;
  overflow-y: auto;
  list-style: none;
}
.upload-list li {
  display: grid;
  grid-template-columns: 18px minmax(0, 1fr) auto;
  align-items: center;
  gap: 8px;
  padding: 6px 4px;
  border-bottom: 1px solid var(--divider);
  color: var(--text-secondary);
  font-size: 12.5px;
}
.upload-list li:last-child {
  border-bottom: 0;
}
.upload-name {
  overflow: hidden;
  color: var(--text);
  text-overflow: ellipsis;
  white-space: nowrap;
}
.upload-size {
  color: var(--text-tertiary);
  font-variant-numeric: tabular-nums;
  white-space: nowrap;
}
.upload-chunk {
  grid-column: 2 / -1;
  color: var(--accent-text);
  font-size: 11.5px;
}
.drive-drawer-backdrop {
  position: fixed;
  z-index: 140;
  inset: 0;
  display: flex;
  justify-content: flex-end;
  background: color-mix(in srgb, var(--text) 28%, transparent);
}
.drive-drawer {
  display: flex;
  flex-direction: column;
  width: 360px;
  max-width: 100%;
  height: 100%;
  background: var(--surface);
  box-shadow: var(--shadow-lg);
}
.drive-drawer-head {
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: 12px;
  padding: 18px 18px 12px;
  border-bottom: 1px solid var(--border);
}
.drive-drawer-head h2 {
  margin: 0;
  font-size: 15px;
  font-weight: 650;
}
.drive-drawer-head p {
  margin: 3px 0 0;
  overflow: hidden;
  color: var(--text-tertiary);
  font-size: 12px;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.drive-drawer-body {
  flex: 1;
  min-height: 0;
  padding: 14px 18px 20px;
  overflow-y: auto;
}
.reference-list {
  display: grid;
  gap: 4px;
  margin: 0;
  padding: 0;
  list-style: none;
}
.reference-list li {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
  padding: 10px 8px;
  border-bottom: 1px solid var(--divider);
}
.reference-list li:last-child {
  border-bottom: 0;
}
.reference-copy {
  display: grid;
  gap: 3px;
  min-width: 0;
}
.reference-copy strong {
  overflow: hidden;
  color: var(--text);
  font-size: 12.5px;
  font-weight: 560;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.reference-copy span {
  color: var(--text-tertiary);
  font-size: 11.5px;
}
</style>
