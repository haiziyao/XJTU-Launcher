<script lang="ts">
import type { PanelRequest as PanelRequestShape } from '../../types';

/**
 * A failed settings read leaves the stored state unknown. Writing defaults
 * back after that would replace the user's saved requests, so persistence is
 * only allowed after a successful load.
 */
export function canPersistSettings(loaded: boolean): boolean {
  return loaded;
}

function comparableRequest(request: PanelRequestShape): PanelRequestShape {
  return {
    ...request,
    headers: request.headers.map((header) => ({ ...header })),
    followRedirects: request.followRedirects !== false,
  };
}

/** True only when the editor holds an actual edit over the stored request. */
export function requestChanged(
  stored: PanelRequestShape | null | undefined,
  draft: PanelRequestShape | null | undefined,
): boolean {
  if (!stored || !draft) return false;
  return JSON.stringify(comparableRequest(stored)) !== JSON.stringify(comparableRequest(draft));
}
</script>

<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref } from 'vue';
import {
  ChevronRight,
  Folder,
  FileJson,
  FolderOpen,
  FolderPlus,
  Pencil,
  Plus,
  RefreshCw,
  Send,
  Trash2,
  Upload,
} from 'lucide-vue-next';
import { open } from '@tauri-apps/plugin-dialog';
import PageHeader from '../../components/ui/PageHeader.vue';
import UiButton from '../../components/ui/UiButton.vue';
import InlineAlert from '../../components/ui/InlineAlert.vue';
import { bridge } from '../../shared/bridge';
import { ACCESS_MARKER, CAMPUS_MARKER, DEFAULT_BASE, openApiDocument } from './openapi';
import type {
  HttpPanelResponse,
  HttpPanelStatus,
  PanelCollection,
  PanelFolder,
  PanelHeader,
  PanelRequest,
  PanelSettings,
} from '../../types';

const PLUGIN_ID = 'cn.xjtu.http-panel';
const LMS_BASE = 'https://lms.xjtu.edu.cn';
const LMS_COOKIE_MARKER = '{{lmsCookie}}';

const settings = ref<PanelSettings>({ collections: [] });
/** True only after the stored settings read succeeded; gates every save. */
const loaded = ref(false);
const selected = ref<{ collection: string; request: string } | null>(null);
const draft = ref<PanelRequest | null>(null);
const status = ref<HttpPanelStatus>({ credential: null, accessToken: null, tokens: [] });
const response = ref<HttpPanelResponse | null>(null);
const loading = ref(false);
const refreshing = ref(false);
const error = ref('');
const profileExpiry = ref<number | null>(null);
const refreshingDocs = ref(false);
const collapsedFolders = ref<string[]>([]);
const collapsedCollections = ref<string[]>([]);
const activeFolder = ref<{ collection: string; folder: string | null } | null>(null);
const editingFolder = ref<string | null>(null);
const folderNameDraft = ref('');

const currentCollection = computed(() =>
  settings.value.collections.find((item) => item.id === selected.value?.collection),
);
const hasDocSources = computed(() =>
  settings.value.collections.some((item) => Boolean(item.source)),
);
const prettyBody = computed(() => {
  const value = response.value?.body ?? '';
  try {
    return JSON.stringify(JSON.parse(value), null, 2);
  } catch {
    return value;
  }
});
const statusTone = computed(() => {
  const code = response.value?.status ?? 0;
  if (code >= 200 && code < 300) return 'ok';
  if (code >= 400) return 'danger';
  return 'muted';
});

function uid(prefix: string): string {
  return `${prefix}-${Date.now().toString(36)}-${Math.random().toString(36).slice(2, 8)}`;
}

function reason(e: unknown): string {
  return e instanceof Error ? e.message : String(e);
}

function makeRequest(name: string, method = 'POST', url = '', body = ''): PanelRequest {
  return { id: uid('req'), name, method, url, headers: [], body, captureToken: false };
}

function lmsRequest(
  name: string,
  method: string,
  path: string,
  body = '',
  followRedirects = true,
): PanelRequest {
  return {
    ...makeRequest(name, method, `${LMS_BASE}${path}`, body),
    headers: [{ key: 'Cookie', value: LMS_COOKIE_MARKER }],
    followRedirects,
  };
}

function lmsCollection(): PanelCollection {
  return {
    id: uid('col'),
    name: '思源学堂',
    requests: [],
    folders: [
      {
        id: uid('folder'),
        name: '附件与资料库',
        requests: [
          lmsRequest('附件直链（302）', 'GET', '/api/uploads/{{uploadId}}/blob', '', false),
          lmsRequest('附件元数据', 'GET', '/api/uploads/{{uploadId}}?preview=true'),
          lmsRequest('课程资料概览', 'POST', '/api/my-courses'),
        ],
        folders: [],
      },
    ],
  };
}

function seed(): PanelSettings {
  return {
    collections: [
      {
        id: uid('col'),
        name: '登录示例',
        folders: [],
        requests: [
          makeRequest(
            '注册前查询昵称',
            'POST',
            `${DEFAULT_BASE}/api/auth/register/lookup`,
            '{\n  "studentNo": ""\n}',
          ),
          makeRequest(
            '注册',
            'POST',
            `${DEFAULT_BASE}/api/auth/register`,
            `{\n  "studentNo": "",\n  "campusCredential": "${CAMPUS_MARKER}",\n  "privacyAccepted": true,\n  "nickname": ""\n}`,
          ),
          {
            ...makeRequest(
              '登录',
              'POST',
              `${DEFAULT_BASE}/api/auth/login`,
              `{\n  "studentNo": "",\n  "campusCredential": "${CAMPUS_MARKER}"\n}`,
            ),
            captureToken: true,
          },
          makeRequest(
            '测试 · 注册前查询昵称',
            'POST',
            `${DEFAULT_BASE}/api-test/auth/register/lookup`,
            '{\n  "studentNo": ""\n}',
          ),
          makeRequest(
            '测试 · 注册',
            'POST',
            `${DEFAULT_BASE}/api-test/auth/register`,
            `{\n  "studentNo": "",\n  "campusCredential": "${CAMPUS_MARKER}",\n  "privacyAccepted": true,\n  "nickname": ""\n}`,
          ),
          {
            ...makeRequest(
              '测试 · 登录',
              'POST',
              `${DEFAULT_BASE}/api-test/auth/login`,
              `{\n  "studentNo": "",\n  "campusCredential": "${CAMPUS_MARKER}"\n}`,
            ),
            captureToken: true,
          },
          {
            ...makeRequest('鉴权接口示例（/api/me）', 'GET', `${DEFAULT_BASE}/api/me`),
            headers: [{ key: 'Authorization', value: `Bearer ${ACCESS_MARKER}` }],
          },
          {
            ...makeRequest('首页接口（/api/index）', 'GET', `${DEFAULT_BASE}/api/index`),
            headers: [{ key: 'Authorization', value: `Bearer ${ACCESS_MARKER}` }],
          },
          {
            ...makeRequest(
              '测试 · 首页接口（/api-test/index）',
              'GET',
              `${DEFAULT_BASE}/api-test/index`,
            ),
            headers: [{ key: 'Authorization', value: `Bearer ${ACCESS_MARKER}` }],
          },
        ],
      },
      lmsCollection(),
    ],
    lmsSeeded: true,
  };
}

function walkFolders(folders: PanelFolder[], visit: (folder: PanelFolder) => void) {
  for (const folder of folders) {
    visit(folder);
    walkFolders(folder.folders, visit);
  }
}

function folderRequests(folders: PanelFolder[]): PanelRequest[] {
  const result: PanelRequest[] = [];
  walkFolders(folders, (folder) => result.push(...folder.requests));
  return result;
}

function allRequests(collection: PanelCollection): PanelRequest[] {
  return [...collection.requests, ...folderRequests(collection.folders)];
}

function normalizeFolders(collection: PanelCollection) {
  if (!Array.isArray(collection.folders)) collection.folders = [];
  if (!Array.isArray(collection.requests)) collection.requests = [];
  walkFolders(collection.folders, (folder) => {
    if (!Array.isArray(folder.requests)) folder.requests = [];
    if (!Array.isArray(folder.folders)) folder.folders = [];
  });
}

function findRequestInFolders(folders: PanelFolder[], id: string): PanelRequest | undefined {
  for (const folder of folders) {
    const request = folder.requests.find((item) => item.id === id);
    if (request) return request;
    const nested = findRequestInFolders(folder.folders, id);
    if (nested) return nested;
  }
  return undefined;
}

function findRequest(collection: PanelCollection, id: string): PanelRequest | undefined {
  return (
    collection.requests.find((item) => item.id === id) ??
    findRequestInFolders(collection.folders, id)
  );
}

function findFolderInFolders(folders: PanelFolder[], id: string): PanelFolder | undefined {
  for (const folder of folders) {
    if (folder.id === id) return folder;
    const nested = findFolderInFolders(folder.folders, id);
    if (nested) return nested;
  }
  return undefined;
}

function findFolder(collection: PanelCollection, id: string): PanelFolder | undefined {
  return findFolderInFolders(collection.folders, id);
}

function folderOfRequestIn(folders: PanelFolder[], requestId: string): PanelFolder | null {
  for (const folder of folders) {
    if (folder.requests.some((item) => item.id === requestId)) return folder;
    const nested = folderOfRequestIn(folder.folders, requestId);
    if (nested) return nested;
  }
  return null;
}

function folderOfRequest(collection: PanelCollection, requestId: string): PanelFolder | null {
  return folderOfRequestIn(collection.folders, requestId);
}

function removeRequestFromFolders(folders: PanelFolder[], requestId: string): boolean {
  for (const folder of folders) {
    const index = folder.requests.findIndex((item) => item.id === requestId);
    if (index >= 0) {
      folder.requests.splice(index, 1);
      return true;
    }
    if (removeRequestFromFolders(folder.folders, requestId)) return true;
  }
  return false;
}

function removeRequestById(collection: PanelCollection, requestId: string): boolean {
  const index = collection.requests.findIndex((item) => item.id === requestId);
  if (index >= 0) {
    collection.requests.splice(index, 1);
    return true;
  }
  return removeRequestFromFolders(collection.folders, requestId);
}

function cloneRequest(request: PanelRequest): PanelRequest {
  return {
    ...request,
    headers: request.headers.map((header) => ({ ...header })),
    followRedirects: request.followRedirects !== false,
  };
}

function selectRequest(collectionId: string, request: PanelRequest) {
  if (selected.value) {
    saveDraft();
    void persist();
  }
  const collection = settings.value.collections.find((item) => item.id === collectionId);
  selected.value = { collection: collectionId, request: request.id };
  activeFolder.value = {
    collection: collectionId,
    folder: collection ? (folderOfRequest(collection, request.id)?.id ?? null) : null,
  };
  draft.value = cloneRequest(request);
  response.value = null;
  error.value = '';
}

function saveDraft() {
  const position = selected.value;
  const value = draft.value;
  if (!position || !value) return;
  const collection = settings.value.collections.find((item) => item.id === position.collection);
  if (!collection) return;
  const request = findRequest(collection, position.request);
  if (!request) return;
  Object.assign(request, cloneRequest(value));
}

async function persist(): Promise<boolean> {
  if (!canPersistSettings(loaded.value)) {
    error.value = '插件设置尚未加载成功，本次修改没有保存。请重新打开接口调试页面。';
    return false;
  }
  saveDraft();
  try {
    await bridge.savePluginSettings(PLUGIN_ID, settings.value);
    return true;
  } catch (e) {
    error.value = `保存插件设置失败：${reason(e)}`;
    return false;
  }
}

function migrate(settings: PanelSettings): boolean {
  let changed = false;
  if (!settings.lmsSeeded) {
    settings.collections.push(lmsCollection());
    settings.lmsSeeded = true;
    changed = true;
  }
  for (const collection of settings.collections) {
    normalizeFolders(collection);
    if (
      collection.source &&
      (collection.name.startsWith('OpenAPI ·') || collection.name.startsWith('Postman'))
    ) {
      const name = fileStem(collection.source);
      if (name && name !== collection.name) {
        collection.name = name;
        changed = true;
      }
    }
    for (const request of allRequests(collection)) {
      const local = request.url.match(/^http:\/\/(127\.0\.0\.1|localhost):8080/);
      if (local) {
        request.url = request.url.replace(local[0], DEFAULT_BASE);
        changed = true;
      }
      if (request.url.includes('/api/auth/login/lookup')) {
        request.url = request.url.replace('/api/auth/login/lookup', '/api/auth/register/lookup');
        changed = true;
      }
      if (request.url.includes('/api-test/auth/login/lookup')) {
        request.url = request.url.replace(
          '/api-test/auth/login/lookup',
          '/api-test/auth/register/lookup',
        );
        changed = true;
      }
      if (request.name === '登录查询') {
        request.name = '注册前查询昵称';
        changed = true;
      }
      if (request.name === '测试 · 登录查询') {
        request.name = '测试 · 注册前查询昵称';
        changed = true;
      }
      if (request.name === '鉴权接口示例' || request.url.endsWith('/api/')) {
        request.name = '鉴权接口示例（/api/me）';
        request.url = `${request.url.replace(/\/api\/$/, '')}/api/me`;
        changed = true;
      }
      const login =
        request.url.endsWith('/api/auth/login') || request.url.endsWith('/api-test/auth/login');
      if (login) {
        let studentNo = '';
        try {
          studentNo = String(JSON.parse(request.body)?.studentNo ?? '');
        } catch {
          // Keep an invalid body irrelevant; the login contract needs a studentNo.
        }
        const next = JSON.stringify({ studentNo, campusCredential: CAMPUS_MARKER }, null, 2);
        if (request.body !== next) {
          request.body = next;
          request.captureToken = true;
          changed = true;
        }
      }
    }
    if (
      collection.name === '登录示例' &&
      !allRequests(collection).some((request) => request.url.endsWith('/api/auth/register'))
    ) {
      const existing = allRequests(collection);
      const origin = existing[0]?.url.match(/^https?:\/\/[^/]+/)?.[0] ?? DEFAULT_BASE;
      const index = collection.requests.findIndex((request) =>
        request.url.endsWith('/api/auth/register/lookup'),
      );
      const register = makeRequest(
        '注册',
        'POST',
        `${origin}/api/auth/register`,
        `{\n  "studentNo": "",\n  "campusCredential": "${CAMPUS_MARKER}",\n  "privacyAccepted": true,\n  "nickname": ""\n}`,
      );
      collection.requests.splice(index >= 0 ? index + 1 : collection.requests.length, 0, register);
      changed = true;
    }
    if (
      collection.name === '登录示例' &&
      !allRequests(collection).some((request) => request.url.endsWith('/api/index'))
    ) {
      const existing = allRequests(collection);
      const origin = existing[0]?.url.match(/^https?:\/\/[^/]+/)?.[0] ?? DEFAULT_BASE;
      const index = collection.requests.findIndex((request) => request.url.endsWith('/api/me'));
      const requests = [
        {
          ...makeRequest('首页接口（/api/index）', 'GET', `${origin}/api/index`),
          headers: [{ key: 'Authorization', value: `Bearer ${ACCESS_MARKER}` }],
        },
        {
          ...makeRequest('测试 · 首页接口（/api-test/index）', 'GET', `${origin}/api-test/index`),
          headers: [{ key: 'Authorization', value: `Bearer ${ACCESS_MARKER}` }],
        },
      ];
      collection.requests.splice(
        index >= 0 ? index + 1 : collection.requests.length,
        0,
        ...requests,
      );
      changed = true;
    }
  }
  return changed;
}

async function load() {
  error.value = '';
  let stored: PanelSettings | null = null;
  try {
    stored = await bridge.pluginSettings<PanelSettings>(PLUGIN_ID);
  } catch (e) {
    // Keep the unknown state instead of seeding defaults that would overwrite
    // the user's saved requests on the next persist.
    loaded.value = false;
    settings.value = { collections: [] };
    error.value = `读取插件设置失败：${reason(e)}。为避免覆盖已保存的请求，本次不会自动保存。`;
    return;
  }
  settings.value =
    stored && Array.isArray(stored.collections) && stored.collections.length ? stored : seed();
  for (const collection of settings.value.collections) normalizeFolders(collection);
  loaded.value = true;
  if (migrate(settings.value)) {
    try {
      await bridge.savePluginSettings(PLUGIN_ID, settings.value);
    } catch (e) {
      error.value = `迁移插件设置失败：${reason(e)}`;
    }
  }
  const first = settings.value.collections[0];
  const request = first ? allRequests(first)[0] : undefined;
  if (first && request) selectRequest(first.id, request);
}

async function loadStatus() {
  try {
    status.value = await bridge.httpPanelStatus();
  } catch {
    status.value = { credential: null, accessToken: null, tokens: [] };
  }
}

function addHeader(key = '', value = '') {
  draft.value?.headers.push({ key, value });
}

function removeHeader(index: number) {
  draft.value?.headers.splice(index, 1);
}

function addTokenHeader(id: string) {
  if (!draft.value) return;
  const marker = `{{${id}}}`;
  const existing = draft.value.headers.find(
    (header) => header.key.trim().toLowerCase() === 'authorization',
  );
  if (existing) existing.value = `Bearer ${marker}`;
  else addHeader('Authorization', `Bearer ${marker}`);
}

function injectCampusBody() {
  if (!draft.value) return;
  try {
    const parsed = JSON.parse(draft.value.body || '{}');
    if (!parsed || typeof parsed !== 'object' || Array.isArray(parsed)) throw new Error();
    parsed.campusCredential = CAMPUS_MARKER;
    draft.value.body = JSON.stringify(parsed, null, 2);
  } catch {
    error.value = '请求体现在不是 JSON 对象，无法注入 campusCredential';
  }
}

async function send() {
  if (loading.value || !draft.value) return;
  saveDraft();
  loading.value = true;
  error.value = '';
  response.value = null;
  try {
    response.value = await bridge.httpPanelRequest({
      method: draft.value.method,
      url: draft.value.url.trim(),
      body: draft.value.body,
      headers: draft.value.headers
        .filter((header) => header.key.trim())
        .map((header) => [header.key.trim(), header.value]),
      captureToken: draft.value.captureToken,
      followRedirects: draft.value.followRedirects !== false,
    });
    await loadStatus();
    await persist();
  } catch (e) {
    error.value = e instanceof Error ? e.message : String(e);
  } finally {
    loading.value = false;
  }
}

async function clearToken() {
  await bridge.httpPanelClear();
  await loadStatus();
}

async function refreshCampusToken() {
  refreshing.value = true;
  error.value = '';
  try {
    const refreshed = await bridge.httpPanelRefreshProfile();
    profileExpiry.value = refreshed.expiresAt;
    await loadStatus();
  } catch (e) {
    error.value = e instanceof Error ? e.message : String(e);
  } finally {
    refreshing.value = false;
  }
}

function newRequest() {
  const preferred = activeFolder.value?.collection ?? currentCollection.value?.id;
  const collection =
    settings.value.collections.find((item) => item.id === preferred) ??
    settings.value.collections[0];
  if (!collection) return;
  const request = makeRequest('新请求', 'GET', '', '');
  const target =
    activeFolder.value?.collection === collection.id && activeFolder.value.folder
      ? findFolder(collection, activeFolder.value.folder)
      : null;
  (target ? target.requests : collection.requests).push(request);
  if (target && collapsedFolders.value.includes(target.id)) {
    collapsedFolders.value = collapsedFolders.value.filter((id) => id !== target.id);
  }
  selectRequest(collection.id, request);
  void persist();
}

function newCollection() {
  const request = makeRequest('新请求', 'GET', '', '');
  const collection: PanelCollection = {
    id: uid('col'),
    name: '新集合',
    requests: [request],
    folders: [],
  };
  settings.value.collections.push(collection);
  selectRequest(collection.id, request);
  void persist();
}

async function removeCurrent() {
  const position = selected.value;
  if (!position) return;
  const collection = settings.value.collections.find((item) => item.id === position.collection);
  if (!collection) return;
  removeRequestById(collection, position.request);
  const nextCollection = settings.value.collections.find((item) => allRequests(item).length > 0);
  const nextRequest = nextCollection ? allRequests(nextCollection)[0] : undefined;
  if (nextCollection && nextRequest) selectRequest(nextCollection.id, nextRequest);
  else {
    selected.value = null;
    draft.value = null;
  }
  await persist();
}

type TreeRow =
  | { kind: 'folder'; folder: PanelFolder; depth: number }
  | { kind: 'request'; request: PanelRequest; depth: number; folderId: string | null };

function treeRows(collection: PanelCollection): TreeRow[] {
  const rows: TreeRow[] = [];
  const walk = (
    requests: PanelRequest[],
    folders: PanelFolder[],
    depth: number,
    folderId: string | null,
  ) => {
    for (const folder of folders) {
      rows.push({ kind: 'folder', folder, depth });
      if (!collapsedFolders.value.includes(folder.id)) {
        walk(folder.requests, folder.folders, depth + 1, folder.id);
      }
    }
    for (const request of requests) {
      rows.push({ kind: 'request', request, depth, folderId });
    }
  };
  walk(collection.requests, collection.folders, 0, null);
  return rows;
}

function rowKey(row: TreeRow): string {
  return row.kind === 'folder' ? row.folder.id : row.request.id;
}

function toggleCollection(id: string) {
  collapsedCollections.value = collapsedCollections.value.includes(id)
    ? collapsedCollections.value.filter((item) => item !== id)
    : [...collapsedCollections.value, id];
}

function selectCollection(collection: PanelCollection) {
  activeFolder.value = { collection: collection.id, folder: null };
}

function toggleFolder(id: string) {
  collapsedFolders.value = collapsedFolders.value.includes(id)
    ? collapsedFolders.value.filter((item) => item !== id)
    : [...collapsedFolders.value, id];
}

function selectFolder(collection: PanelCollection, folder: PanelFolder) {
  activeFolder.value = { collection: collection.id, folder: folder.id };
}

function beginRename(folder: PanelFolder) {
  editingFolder.value = folder.id;
  folderNameDraft.value = folder.name;
}

function commitRename() {
  const id = editingFolder.value;
  const name = folderNameDraft.value.trim();
  editingFolder.value = null;
  if (!id || !name) return;
  for (const collection of settings.value.collections) {
    const folder = findFolder(collection, id);
    if (folder) {
      folder.name = name;
      void persist();
      return;
    }
  }
}

function newFolder() {
  const preferred = activeFolder.value?.collection ?? currentCollection.value?.id;
  const collection =
    settings.value.collections.find((item) => item.id === preferred) ??
    settings.value.collections[0];
  if (!collection) return;
  const folder: PanelFolder = {
    id: uid('folder'),
    name: '新文件夹',
    requests: [],
    folders: [],
  };
  collection.folders.push(folder);
  activeFolder.value = { collection: collection.id, folder: folder.id };
  beginRename(folder);
  void persist();
}

function detachFolder(folders: PanelFolder[], id: string): PanelFolder | null {
  for (let index = 0; index < folders.length; index += 1) {
    if (folders[index].id === id) return folders.splice(index, 1)[0];
    const nested = detachFolder(folders[index].folders, id);
    if (nested) return nested;
  }
  return null;
}

function removeFolder(collection: PanelCollection, folder: PanelFolder) {
  const removed = detachFolder(collection.folders, folder.id);
  if (!removed) return;
  collection.requests.push(...removed.requests);
  collection.folders.push(...removed.folders);
  if (activeFolder.value?.folder === folder.id) {
    activeFolder.value = { collection: collection.id, folder: null };
  }
  collapsedFolders.value = collapsedFolders.value.filter((id) => id !== folder.id);
  void persist();
}

function parsePostmanUrl(url: unknown): string {
  if (typeof url === 'string') return url;
  const value = url as Record<string, unknown> | null;
  if (!value) return '';
  if (typeof value.raw === 'string') return value.raw;
  const protocol = typeof value.protocol === 'string' ? value.protocol : 'http';
  const host = Array.isArray(value.host) ? value.host.join('.') : String(value.host ?? '');
  const path = Array.isArray(value.path) ? value.path.join('/') : String(value.path ?? '');
  return `${protocol}://${host}${path ? `/${path}` : ''}`;
}

function fromPostmanItem(item: Record<string, unknown>, fallback: string): PanelRequest | null {
  const request = (item.request ?? item) as Record<string, unknown>;
  if (!request || typeof request !== 'object') return null;
  if (!('method' in request) && !('url' in request)) return null;
  const headers: PanelHeader[] = Array.isArray(request.header)
    ? (request.header as Record<string, unknown>[])
        .filter((header) => header && !header.disabled)
        .map((header) => ({
          key: String(header.key ?? ''),
          value: String(header.value ?? ''),
        }))
    : [];
  const bodyValue = request.body as Record<string, unknown> | undefined;
  const body = typeof bodyValue?.raw === 'string' ? bodyValue.raw : '';
  const url = parsePostmanUrl(request.url);
  return {
    id:
      typeof item.id === 'string' && item.id
        ? item.id
        : typeof request.id === 'string' && request.id
          ? request.id
          : `postman:${String(request.method ?? 'GET').toUpperCase()}:${url}`,
    name: String(item.name ?? request.name ?? fallback),
    method: String(request.method ?? 'GET').toUpperCase(),
    url,
    headers,
    body,
    captureToken: false,
  };
}

function postmanTree(
  items: unknown[],
  prefix: string,
  path = '',
): { requests: PanelRequest[]; folders: PanelFolder[] } {
  const requests: PanelRequest[] = [];
  const folders: PanelFolder[] = [];
  items.forEach((raw, index) => {
    if (!raw || typeof raw !== 'object') return;
    const item = raw as Record<string, unknown>;
    const name = String(item.name ?? prefix);
    const itemPath = `${path}/${index}`;
    if (Array.isArray(item.item)) {
      const children = postmanTree(item.item, name, itemPath);
      folders.push({
        id: `postman:${itemPath}`,
        name,
        requests: children.requests,
        folders: children.folders,
      });
    } else {
      const request = fromPostmanItem(item, prefix);
      if (request) requests.push(request);
    }
  });
  return { requests, folders };
}

function parseDocument(
  text: string,
  fallbackName: string,
): { name: string; requests: PanelRequest[]; folders: PanelFolder[] } {
  const doc = JSON.parse(text) as Record<string, unknown>;
  const info = doc.info as Record<string, unknown> | undefined;
  if (typeof doc.openapi === 'string' || typeof doc.swagger === 'string') {
    const parsed = openApiDocument(doc, fallbackName);
    return { ...parsed, name: fileStem(fallbackName) };
  }
  if (Array.isArray(doc.item)) {
    const tree = postmanTree(doc.item, String(info?.name ?? fallbackName));
    return { name: fileStem(fallbackName), ...tree };
  }
  throw new Error('只支持 Postman Collection v2.1 或 OpenAPI JSON');
}

function baseName(path: string): string {
  return path.split(/[\\/]/).pop() || path;
}

function fileStem(path: string): string {
  return baseName(path).replace(/\.json$/i, '');
}

async function pickDoc() {
  let picked: string | string[] | null = null;
  try {
    picked = await open({
      multiple: false,
      directories: false,
      title: '选择 API 文档',
      filters: [{ name: 'API 文档', extensions: ['json'] }],
    });
  } catch (e) {
    error.value = `打开文件选择器失败：${e instanceof Error ? e.message : String(e)}`;
    return;
  }
  if (!picked || Array.isArray(picked)) return;
  try {
    const parsed = parseDocument(await bridge.httpPanelReadDoc(picked), baseName(picked));
    const first = [...parsed.requests, ...folderRequests(parsed.folders)][0];
    if (!first) {
      error.value = '导入的文档里没有可用的请求';
      return;
    }
    const collection: PanelCollection = {
      id: uid('col'),
      name: parsed.name,
      requests: parsed.requests,
      folders: parsed.folders,
      source: picked,
    };
    settings.value.collections.push(collection);
    selectRequest(collection.id, first);
    await persist();
  } catch (e) {
    error.value = `导入失败：${e instanceof Error ? e.message : String(e)}`;
  }
}

async function refreshDocs(silent = false) {
  const collections = settings.value.collections.filter((item) => item.source);
  if (!collections.length || refreshingDocs.value) return;
  refreshingDocs.value = true;
  let updated = 0;
  for (const collection of collections) {
    try {
      const parsed = parseDocument(
        await bridge.httpPanelReadDoc(collection.source as string),
        baseName(collection.source as string),
      );
      if (!parsed.requests.length && !folderRequests(parsed.folders).length) continue;
      collection.name = parsed.name;
      collection.requests = parsed.requests;
      collection.folders = parsed.folders;
      updated += 1;
    } catch (e) {
      if (!silent) {
        error.value = `刷新 ${collection.name} 失败：${e instanceof Error ? e.message : String(e)}`;
      }
    }
  }
  if (!updated) {
    refreshingDocs.value = false;
    return;
  }
  const collection = currentCollection.value;
  if (collection) {
    const request = selected.value ? findRequest(collection, selected.value.request) : undefined;
    const first = allRequests(collection)[0];
    if (request) {
      // The document is the source of truth after a refresh.
      draft.value = cloneRequest(request);
    } else if (first) {
      selectRequest(collection.id, first);
    }
  }
  await persist();
  refreshingDocs.value = false;
}

onMounted(async () => {
  await load();
  await loadStatus();
  // Re-parse any imported document so doc edits show up without rebuilding.
  await refreshDocs(true);
});
onBeforeUnmount(() => {
  // Never flush a partial/default state after a failed read, and only write
  // when the editor actually differs from what is already stored.
  if (canPersistSettings(loaded.value)) {
    const position = selected.value;
    const collection = position
      ? settings.value.collections.find((item) => item.id === position.collection)
      : undefined;
    const stored = collection && position ? findRequest(collection, position.request) : undefined;
    if (requestChanged(stored, draft.value)) {
      saveDraft();
      void bridge.savePluginSettings(PLUGIN_ID, settings.value);
    }
  }
  // The accessToken lives only in the backend while this panel is open.
  void bridge.httpPanelClear();
});
</script>

<template>
  <section class="desktop-page http-panel">
    <PageHeader
      title="接口调试"
      description="Postman 式请求；系统 token 由后台注入，首次 Bearer 请求会自动登录获取 accessToken"
    >
      <template #actions>
        <UiButton variant="ghost" :disabled="refreshing" @click="refreshCampusToken">
          <RefreshCw :size="14" :class="{ spin: refreshing }" />刷新学籍 token
        </UiButton>
        <UiButton variant="ghost" :disabled="!status.accessToken" @click="clearToken">
          <Trash2 :size="14" />清空 token
        </UiButton>
      </template>
    </PageHeader>

    <InlineAlert v-if="error" tone="error" :title="error" />

    <div class="panel-layout">
      <aside class="collections">
        <div class="collections-head">
          <b>本地集合</b>
          <button type="button" class="icon-btn" title="新建集合" @click="newCollection">
            <FolderPlus :size="15" />
          </button>
          <button
            v-if="settings.collections.length"
            type="button"
            class="icon-btn"
            title="新建文件夹"
            @click="newFolder"
          >
            <Folder :size="15" />
          </button>
          <button
            type="button"
            class="icon-btn"
            title="选择 Postman Collection / OpenAPI JSON 文件"
            @click="pickDoc"
          >
            <Upload :size="15" />
          </button>
          <button
            v-if="hasDocSources"
            type="button"
            class="icon-btn"
            title="重新解析本地文档"
            :disabled="refreshingDocs"
            @click="refreshDocs()"
          >
            <RefreshCw :size="15" :class="{ spin: refreshingDocs }" />
          </button>
        </div>
        <div v-for="collection in settings.collections" :key="collection.id" class="collection">
          <div
            class="folder-row collection-row"
            :class="{
              on: activeFolder?.collection === collection.id && activeFolder.folder === null,
            }"
            :title="collection.source ?? collection.name"
            @click="selectCollection(collection)"
          >
            <button
              type="button"
              class="chevron"
              :title="collapsedCollections.includes(collection.id) ? '展开' : '收起'"
              @click.stop="toggleCollection(collection.id)"
            >
              <ChevronRight
                :size="13"
                :class="{ open: !collapsedCollections.includes(collection.id) }"
              />
            </button>
            <FileJson v-if="collection.source" :size="13" />
            <FolderOpen v-else-if="!collapsedCollections.includes(collection.id)" :size="13" />
            <Folder v-else :size="13" />
            <span class="folder-name">{{ collection.name }}</span>
          </div>
          <template v-if="!collapsedCollections.includes(collection.id)">
            <template v-for="row in treeRows(collection)" :key="rowKey(row)">
              <div
                v-if="row.kind === 'folder'"
                class="folder-row"
                :class="{
                  on:
                    activeFolder?.collection === collection.id &&
                    activeFolder.folder === row.folder.id,
                }"
                :style="{ paddingLeft: `${16 + row.depth * 12}px` }"
                :title="'双击重命名：' + row.folder.name"
                @click="selectFolder(collection, row.folder)"
                @dblclick.stop="beginRename(row.folder)"
              >
                <button
                  type="button"
                  class="chevron"
                  :title="collapsedFolders.includes(row.folder.id) ? '展开' : '收起'"
                  @click.stop="toggleFolder(row.folder.id)"
                >
                  <ChevronRight
                    :size="13"
                    :class="{ open: !collapsedFolders.includes(row.folder.id) }"
                  />
                </button>
                <FolderOpen v-if="!collapsedFolders.includes(row.folder.id)" :size="13" />
                <Folder v-else :size="13" />
                <input
                  v-if="editingFolder === row.folder.id"
                  v-model="folderNameDraft"
                  class="folder-name-input"
                  spellcheck="false"
                  @click.stop
                  @keydown.enter.prevent="commitRename"
                  @keydown.esc.prevent="editingFolder = null"
                  @blur="commitRename"
                />
                <span v-else class="folder-name">{{ row.folder.name }}</span>
                <button
                  type="button"
                  class="folder-remove"
                  title="删除文件夹（接口移到集合根）"
                  @click.stop="removeFolder(collection, row.folder)"
                >
                  <Trash2 :size="12" />
                </button>
              </div>
              <button
                v-else
                type="button"
                class="request-item"
                :class="{ on: selected?.request === row.request.id }"
                :style="{ paddingLeft: `${20 + row.depth * 12}px` }"
                @click="selectRequest(collection.id, row.request)"
              >
                <span class="method">{{ row.request.method }}</span>
                <span class="request-name">{{ row.request.name }}</span>
              </button>
            </template>
          </template>
        </div>
        <div class="collections-actions">
          <UiButton variant="ghost" size="sm" @click="newRequest"
            ><Plus :size="13" />新建请求</UiButton
          >
          <UiButton v-if="draft" variant="ghost" size="sm" danger @click="removeCurrent">
            <Trash2 :size="13" />删除
          </UiButton>
        </div>
      </aside>

      <div v-if="draft" class="editor">
        <div class="url-row">
          <select v-model="draft.method" class="method-select">
            <option>GET</option>
            <option>POST</option>
            <option>PUT</option>
            <option>PATCH</option>
            <option>DELETE</option>
          </select>
          <input
            v-model="draft.url"
            class="url-input"
            type="url"
            placeholder="请求地址"
            spellcheck="false"
          />
          <UiButton variant="primary" :disabled="loading || !draft.url" @click="send">
            <Send :size="14" />{{ loading ? '请求中' : '发送' }}
          </UiButton>
        </div>

        <div class="section headers-section">
          <div class="section-head">
            <b>请求头</b>
            <button type="button" class="chip" @click="addHeader()">添加请求头</button>
          </div>
          <div class="token-chips">
            <span class="token-chips-label">系统 token：</span>
            <span v-if="profileExpiry" class="token-chips-label">
              学籍有效期 {{ new Date(profileExpiry * 1000).toLocaleString('zh-CN') }}
            </span>
            <button
              v-for="token in status.tokens"
              :key="token.id"
              type="button"
              class="chip"
              :disabled="!token.masked"
              :title="
                token.masked ? `Authorization: Bearer {{${token.id}}}` : '当前账号没有这个 token'
              "
              @click="addTokenHeader(token.id)"
            >
              {{ token.label }} {{ token.masked ?? '不可用' }}
            </button>
          </div>
          <div v-if="!draft.headers.length" class="empty">没有请求头</div>
          <div v-for="(header, index) in draft.headers" :key="index" class="header-row">
            <input v-model="header.key" placeholder="名称" spellcheck="false" />
            <input v-model="header.value" placeholder="值" spellcheck="false" />
            <button type="button" class="icon-btn" title="删除" @click="removeHeader(index)">
              <Trash2 :size="14" />
            </button>
          </div>
        </div>

        <div class="section body-section">
          <div class="section-head">
            <b>JSON 请求体</b>
            <button type="button" class="chip" @click="injectCampusBody">
              注入 campusCredential
            </button>
            <label class="check">
              <input v-model="draft.captureToken" type="checkbox" />保存返回的 accessToken
            </label>
            <label class="check">
              <input v-model="draft.followRedirects" type="checkbox" />跟随重定向
            </label>
          </div>
          <textarea v-model="draft.body" spellcheck="false" rows="10" placeholder="{}" />
        </div>

        <div class="section response-pane">
          <template v-if="response">
            <div class="response-head">
              <span class="status" :class="statusTone">{{ response.status }}</span>
              <span class="meta">{{ response.durationMs }} ms</span>
              <span class="meta">{{ response.contentType || '未知类型' }}</span>
              <span v-if="response.autoLogin" class="meta">已自动登录</span>
            </div>
            <details class="headers">
              <summary>响应头（{{ response.headers.length }}）</summary>
              <table>
                <tbody>
                  <tr v-for="[name, value] in response.headers" :key="name + value">
                    <th>{{ name }}</th>
                    <td>{{ value }}</td>
                  </tr>
                </tbody>
              </table>
            </details>
            <pre class="body">{{ prettyBody }}</pre>
          </template>
          <div v-else class="empty response-empty">发送请求后在这里查看响应</div>
        </div>
      </div>
      <div v-else class="editor empty">选择左侧请求，或新建一个请求。</div>
    </div>
  </section>
</template>

<style scoped>
.http-panel {
  display: flex;
  flex-direction: column;
  gap: 12px;
}
.spin {
  animation: spin 1s linear infinite;
}
@keyframes spin {
  to {
    transform: rotate(360deg);
  }
}
.panel-layout {
  display: grid;
  grid-template-columns: 280px minmax(0, 1fr);
  gap: 12px;
  min-height: 0;
}
.collections {
  border: 1px solid var(--border);
  border-radius: var(--radius-lg);
  background: var(--panel, var(--surface));
  padding: 10px;
  display: flex;
  flex-direction: column;
  gap: 6px;
  overflow: auto;
}
.collections-head {
  display: flex;
  align-items: center;
  gap: 6px;
  color: var(--text-secondary);
  font-size: 12px;
}
.collections-head b {
  flex: 1;
  color: var(--text);
  font-size: 13px;
}
.icon-btn {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 26px;
  height: 26px;
  border: 0;
  border-radius: 6px;
  background: transparent;
  color: var(--text-secondary);
}
.icon-btn:hover {
  background: var(--surface-hover);
}
.collection {
  display: flex;
  flex-direction: column;
  gap: 2px;
}
.collection-name {
  padding: 6px 4px 2px;
  color: var(--text-tertiary);
  font-size: 11px;
}
.folder-row {
  display: flex;
  align-items: center;
  gap: 4px;
  min-height: 28px;
  padding: 4px 6px;
  border-radius: 6px;
  color: var(--text-secondary);
  font-size: 12px;
  cursor: pointer;
  user-select: none;
}
.folder-row:hover {
  background: var(--surface-hover);
}
.folder-row.on {
  color: var(--accent);
  background: var(--accent-soft, var(--surface-subtle));
}
.folder-name {
  flex: 1;
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  font-weight: 500;
}
.folder-name-input {
  flex: 1;
  min-width: 0;
  height: 22px;
  border: 1px solid var(--border-strong);
  border-radius: 4px;
  background: var(--control-bg, #fff);
  color: var(--text);
  padding: 0 5px;
  font: inherit;
}
.chevron {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 18px;
  height: 20px;
  padding: 0;
  border: 0;
  background: transparent;
  color: var(--text-tertiary);
}
.chevron svg {
  transition: transform 0.15s var(--ease-out, ease);
}
.chevron svg.open {
  transform: rotate(90deg);
}
.folder-remove {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 20px;
  height: 20px;
  padding: 0;
  border: 0;
  border-radius: 4px;
  background: transparent;
  color: var(--text-tertiary);
  opacity: 0;
}
.folder-row:hover .folder-remove {
  opacity: 1;
}
.folder-remove:hover {
  color: var(--danger);
  background: var(--danger-soft, #fdefed);
}
.request-item {
  display: flex;
  align-items: center;
  gap: 8px;
  width: 100%;
  padding: 6px 8px;
  border: 0;
  border-radius: 6px;
  background: transparent;
  color: var(--text-secondary);
  text-align: left;
}
.request-item:hover {
  background: var(--surface-hover);
}
.request-item.on {
  background: var(--accent-soft, var(--surface-subtle));
  color: var(--accent);
}
.method {
  width: 42px;
  flex-shrink: 0;
  color: var(--text-tertiary);
  font-size: 10.5px;
  font-weight: 600;
}
.request-name {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  font-size: 12.5px;
}
.collections-actions {
  display: flex;
  gap: 6px;
  margin-top: auto;
  padding-top: 8px;
}
.editor {
  min-width: 0;
  display: flex;
  flex-direction: column;
  gap: 10px;
}
.headers-section {
  flex: 0 0 auto;
  height: 170px;
  overflow: auto;
}
.body-section {
  flex: 0 0 auto;
  height: 180px;
}
.body-section textarea {
  flex: 1;
  min-height: 0;
  resize: none;
}
.response-pane {
  flex: 0 0 auto;
  height: 380px;
  display: flex;
  flex-direction: column;
  gap: 8px;
  overflow: hidden;
}
.response-pane .headers {
  flex: 0 1 auto;
  max-height: 170px;
  overflow: auto;
}
.response-pane .body {
  flex: 1;
  min-height: 0;
  max-height: none;
}
.response-empty {
  display: grid;
  place-items: center;
  flex: 1;
}
.url-row {
  display: flex;
  gap: 8px;
}
.method-select {
  width: 92px;
  height: 36px;
  border: 1px solid var(--border-strong);
  border-radius: var(--radius-sm);
  background: var(--control-bg, #fff);
  color: var(--text);
  padding: 0 8px;
}
.url-input {
  flex: 1;
  min-width: 0;
  height: 36px;
  border: 1px solid var(--border-strong);
  border-radius: var(--radius-sm);
  background: var(--control-bg, #fff);
  color: var(--text);
  padding: 0 10px;
  font-family: var(--font-mono);
  font-size: 12.5px;
}
.section {
  border: 1px solid var(--border);
  border-radius: var(--radius-lg);
  background: var(--panel, var(--surface));
  padding: 12px;
  display: flex;
  flex-direction: column;
  gap: 8px;
}
.section-head {
  display: flex;
  align-items: center;
  gap: 8px;
  flex-wrap: wrap;
}
.section-head b {
  flex: 1;
  font-size: 13px;
}
.chip {
  height: 26px;
  padding: 0 9px;
  border: 1px solid var(--border);
  border-radius: 999px;
  background: transparent;
  color: var(--text-secondary);
  font-size: 11.5px;
}
.chip:hover {
  border-color: var(--accent);
  color: var(--accent);
}
.check {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  color: var(--text-secondary);
  font-size: 12px;
}
.header-row {
  display: flex;
  gap: 6px;
}
.header-row input {
  flex: 1;
  min-width: 0;
  height: 30px;
  border: 1px solid var(--border-strong);
  border-radius: var(--radius-sm);
  background: var(--control-bg, #fff);
  color: var(--text);
  padding: 0 8px;
  font-family: var(--font-mono);
  font-size: 12px;
}
.token-chips {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 6px;
}
.token-chips-label {
  color: var(--text-tertiary);
  font-size: 11.5px;
}
.empty {
  color: var(--text-tertiary);
  font-size: 12px;
}
textarea {
  width: 100%;
  border: 1px solid var(--border-strong);
  border-radius: var(--radius-sm);
  background: var(--control-bg, #fff);
  color: var(--text);
  padding: 10px;
  font-family: var(--font-mono);
  font-size: 12px;
  line-height: 1.6;
  resize: vertical;
}
.response-head {
  display: flex;
  align-items: center;
  gap: 10px;
}
.status {
  padding: 2px 8px;
  border-radius: 999px;
  font-size: 12px;
  font-weight: 600;
  font-variant-numeric: tabular-nums;
}
.status.ok {
  background: var(--success-soft, #ebf6ef);
  color: var(--success, #2c8653);
}
.status.danger {
  background: var(--danger-soft, #fdefed);
  color: var(--danger, #c23a2f);
}
.status.muted {
  background: var(--surface-sunken);
  color: var(--text-secondary);
}
.meta {
  color: var(--text-tertiary);
  font-size: 12px;
}
.headers summary {
  color: var(--text-secondary);
  font-size: 12.5px;
  cursor: pointer;
}
.headers table {
  width: 100%;
  margin-top: 8px;
  border-collapse: collapse;
  font-size: 12px;
}
.headers th,
.headers td {
  text-align: left;
  padding: 4px 8px;
  border-top: 1px solid var(--divider, var(--border));
  vertical-align: top;
  word-break: break-all;
}
.headers th {
  color: var(--text-tertiary);
  font-weight: 500;
  width: 180px;
}
.body {
  margin: 0;
  padding: 12px;
  max-height: 420px;
  overflow: auto;
  border: 1px solid var(--border);
  border-radius: var(--radius);
  background: var(--surface-subtle);
  font-family: var(--font-mono);
  font-size: 12px;
  line-height: 1.6;
  white-space: pre-wrap;
  word-break: break-word;
}
@media (max-width: 900px) {
  .panel-layout {
    grid-template-columns: minmax(0, 1fr);
  }
  .collections {
    max-height: 240px;
  }
}
</style>
