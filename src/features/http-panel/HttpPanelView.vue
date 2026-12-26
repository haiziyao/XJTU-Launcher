<script lang="ts">
export { canPersistSettings, requestChanged } from './collections';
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
import { CAMPUS_MARKER } from './openapi';
import {
  PLUGIN_ID,
  allRequests,
  baseName,
  buildTreeRows,
  canPersistSettings,
  cloneRequest,
  detachFolder,
  findFolder,
  findRequest,
  folderOfRequest,
  folderRequests,
  makeRequest,
  migrate,
  normalizeFolders,
  parseDocument,
  removeRequestById,
  requestChanged,
  rowKey,
  seed,
  uid,
  type TreeRow,
} from './collections';
import type {
  HttpPanelResponse,
  HttpPanelStatus,
  PanelCollection,
  PanelFolder,
  PanelRequest,
  PanelSettings,
} from '../../types';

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

function reason(e: unknown): string {
  return e instanceof Error ? e.message : String(e);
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

function treeRows(collection: PanelCollection): TreeRow[] {
  return buildTreeRows(collection, collapsedFolders.value);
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
