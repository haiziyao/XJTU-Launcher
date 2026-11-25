<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref } from 'vue';
import { FolderPlus, Plus, RefreshCw, Send, Trash2, Upload } from 'lucide-vue-next';
import { open } from '@tauri-apps/plugin-dialog';
import PageHeader from '../../components/ui/PageHeader.vue';
import UiButton from '../../components/ui/UiButton.vue';
import InlineAlert from '../../components/ui/InlineAlert.vue';
import { bridge } from '../../shared/bridge';
import { ACCESS_MARKER, CAMPUS_MARKER, DEFAULT_BASE, openApiRequests } from './openapi';
import type {
  HttpPanelResponse,
  HttpPanelStatus,
  PanelCollection,
  PanelHeader,
  PanelRequest,
  PanelSettings,
} from '../../types';

const PLUGIN_ID = 'cn.xjtu.http-panel';

const settings = ref<PanelSettings>({ collections: [] });
const selected = ref<{ collection: string; request: string } | null>(null);
const draft = ref<PanelRequest | null>(null);
const status = ref<HttpPanelStatus>({ credential: null, accessToken: null, tokens: [] });
const response = ref<HttpPanelResponse | null>(null);
const loading = ref(false);
const refreshing = ref(false);
const error = ref('');
const profileExpiry = ref<number | null>(null);
const refreshingDocs = ref(false);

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

function makeRequest(name: string, method = 'POST', url = '', body = ''): PanelRequest {
  return { id: uid('req'), name, method, url, headers: [], body, captureToken: false };
}

function seed(): PanelSettings {
  return {
    collections: [
      {
        id: uid('col'),
        name: '登录示例',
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
    ],
  };
}

function cloneRequest(request: PanelRequest): PanelRequest {
  return {
    ...request,
    headers: request.headers.map((header) => ({ ...header })),
  };
}

function selectRequest(collectionId: string, request: PanelRequest) {
  if (selected.value) {
    saveDraft();
    void persist();
  }
  selected.value = { collection: collectionId, request: request.id };
  draft.value = cloneRequest(request);
  response.value = null;
  error.value = '';
}

function saveDraft() {
  const position = selected.value;
  const value = draft.value;
  if (!position || !value) return;
  const collection = settings.value.collections.find((item) => item.id === position.collection);
  const index = collection?.requests.findIndex((item) => item.id === position.request) ?? -1;
  if (!collection || index < 0) return;
  collection.requests[index] = cloneRequest(value);
}

async function persist() {
  saveDraft();
  try {
    await bridge.savePluginSettings(PLUGIN_ID, settings.value);
  } catch (e) {
    error.value = e instanceof Error ? e.message : String(e);
  }
}

function migrate(settings: PanelSettings): boolean {
  let changed = false;
  for (const collection of settings.collections) {
    for (const request of collection.requests) {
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
      !collection.requests.some((request) => request.url.endsWith('/api/auth/register'))
    ) {
      const origin = collection.requests[0]?.url.match(/^https?:\/\/[^/]+/)?.[0] ?? DEFAULT_BASE;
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
      !collection.requests.some((request) => request.url.endsWith('/api/index'))
    ) {
      const origin = collection.requests[0]?.url.match(/^https?:\/\/[^/]+/)?.[0] ?? DEFAULT_BASE;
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
  try {
    const stored = await bridge.pluginSettings<PanelSettings>(PLUGIN_ID);
    settings.value =
      stored && Array.isArray(stored.collections) && stored.collections.length ? stored : seed();
    if (migrate(settings.value)) await bridge.savePluginSettings(PLUGIN_ID, settings.value);
  } catch {
    settings.value = seed();
  }
  const first = settings.value.collections[0];
  if (first?.requests[0]) selectRequest(first.id, first.requests[0]);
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
  const collection = currentCollection.value ?? settings.value.collections[0];
  if (!collection) return;
  const request = makeRequest('新请求', 'GET', '', '');
  collection.requests.push(request);
  selectRequest(collection.id, request);
  void persist();
}

function newCollection() {
  const collection: PanelCollection = {
    id: uid('col'),
    name: '新集合',
    requests: [makeRequest('新请求', 'GET', '', '')],
  };
  settings.value.collections.push(collection);
  selectRequest(collection.id, collection.requests[0]);
  void persist();
}

async function removeCurrent() {
  const position = selected.value;
  if (!position) return;
  const collection = settings.value.collections.find((item) => item.id === position.collection);
  if (!collection) return;
  collection.requests = collection.requests.filter((item) => item.id !== position.request);
  const nextCollection = settings.value.collections.find((item) => item.requests.length);
  if (nextCollection) selectRequest(nextCollection.id, nextCollection.requests[0]);
  else {
    selected.value = null;
    draft.value = null;
  }
  await persist();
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

function flattenPostman(items: unknown[], prefix: string): PanelRequest[] {
  const result: PanelRequest[] = [];
  for (const raw of items) {
    if (!raw || typeof raw !== 'object') continue;
    const item = raw as Record<string, unknown>;
    if (Array.isArray(item.item)) {
      result.push(...flattenPostman(item.item, String(item.name ?? prefix)));
    } else {
      const request = fromPostmanItem(item, prefix);
      if (request) result.push(request);
    }
  }
  return result;
}

function parseDocument(
  text: string,
  fallbackName: string,
): { name: string; requests: PanelRequest[] } {
  const doc = JSON.parse(text) as Record<string, unknown>;
  const info = doc.info as Record<string, unknown> | undefined;
  if (typeof doc.openapi === 'string' || typeof doc.swagger === 'string') {
    return {
      name: `OpenAPI · ${String(info?.title ?? fallbackName)}`,
      requests: openApiRequests(doc),
    };
  }
  if (Array.isArray(doc.item)) {
    return {
      name: String(info?.name ?? fallbackName),
      requests: flattenPostman(doc.item, String(info?.name ?? fallbackName)),
    };
  }
  throw new Error('只支持 Postman Collection v2.1 或 OpenAPI JSON');
}

function baseName(path: string): string {
  return path.split(/[\\/]/).pop() || path;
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
    if (!parsed.requests.length) {
      error.value = '导入的文档里没有可用的请求';
      return;
    }
    const collection: PanelCollection = {
      id: uid('col'),
      name: parsed.name,
      requests: parsed.requests,
      source: picked,
    };
    settings.value.collections.push(collection);
    selectRequest(collection.id, collection.requests[0]);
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
      if (!parsed.requests.length) continue;
      collection.name = parsed.name;
      collection.requests = parsed.requests;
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
    const request = collection.requests.find((item) => item.id === selected.value?.request);
    if (request) {
      // The document is the source of truth after a refresh.
      draft.value = cloneRequest(request);
    } else {
      selectRequest(collection.id, collection.requests[0]);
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
  saveDraft();
  void bridge.savePluginSettings(PLUGIN_ID, settings.value);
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
          <div class="collection-name" :title="collection.source ?? collection.name">
            {{ collection.name }}
          </div>
          <button
            v-for="request in collection.requests"
            :key="request.id"
            type="button"
            class="request-item"
            :class="{ on: selected?.request === request.id }"
            @click="selectRequest(collection.id, request)"
          >
            <span class="method">{{ request.method }}</span>
            <span class="request-name">{{ request.name }}</span>
          </button>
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

        <div class="section">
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

        <div class="section">
          <div class="section-head">
            <b>JSON 请求体</b>
            <button type="button" class="chip" @click="injectCampusBody">
              注入 campusCredential
            </button>
            <label class="check">
              <input v-model="draft.captureToken" type="checkbox" />保存返回的 accessToken
            </label>
          </div>
          <textarea v-model="draft.body" spellcheck="false" rows="10" placeholder="{}" />
        </div>

        <div v-if="response" class="section response">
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
  grid-template-columns: 260px minmax(0, 1fr);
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
  gap: 12px;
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
    max-height: 220px;
  }
}
</style>
