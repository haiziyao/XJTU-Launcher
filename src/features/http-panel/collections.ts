import { ACCESS_MARKER, CAMPUS_MARKER, DEFAULT_BASE, openApiDocument } from './openapi';
import type {
  PanelCollection,
  PanelFolder,
  PanelHeader,
  PanelRequest,
  PanelSettings,
} from '../../types';

export const PLUGIN_ID = 'cn.xjtu.http-panel';
const LMS_BASE = 'https://lms.xjtu.edu.cn';
const LMS_COOKIE_MARKER = '{{lmsCookie}}';

export type TreeRow =
  | { kind: 'folder'; folder: PanelFolder; depth: number }
  | { kind: 'request'; request: PanelRequest; depth: number; folderId: string | null };

/**
 * A failed settings read leaves the stored state unknown. Writing defaults
 * back after that would replace the user's saved requests, so persistence is
 * only allowed after a successful load.
 */
export function canPersistSettings(loaded: boolean): boolean {
  return loaded;
}

export function cloneRequest(request: PanelRequest): PanelRequest {
  return {
    ...request,
    headers: request.headers.map((header) => ({ ...header })),
    followRedirects: request.followRedirects !== false,
  };
}

/** True only when the editor holds an actual edit over the stored request. */
export function requestChanged(
  stored: PanelRequest | null | undefined,
  draft: PanelRequest | null | undefined,
): boolean {
  if (!stored || !draft) return false;
  return JSON.stringify(cloneRequest(stored)) !== JSON.stringify(cloneRequest(draft));
}

export function uid(prefix: string): string {
  return `${prefix}-${Date.now().toString(36)}-${Math.random().toString(36).slice(2, 8)}`;
}

export function makeRequest(name: string, method = 'POST', url = '', body = ''): PanelRequest {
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

export function lmsCollection(): PanelCollection {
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

export function seed(): PanelSettings {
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

export function walkFolders(folders: PanelFolder[], visit: (folder: PanelFolder) => void) {
  for (const folder of folders) {
    visit(folder);
    walkFolders(folder.folders, visit);
  }
}

export function folderRequests(folders: PanelFolder[]): PanelRequest[] {
  const result: PanelRequest[] = [];
  walkFolders(folders, (folder) => result.push(...folder.requests));
  return result;
}

export function allRequests(collection: PanelCollection): PanelRequest[] {
  return [...collection.requests, ...folderRequests(collection.folders)];
}

export function normalizeFolders(collection: PanelCollection) {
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

export function findRequest(collection: PanelCollection, id: string): PanelRequest | undefined {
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

export function findFolder(collection: PanelCollection, id: string): PanelFolder | undefined {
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

export function folderOfRequest(
  collection: PanelCollection,
  requestId: string,
): PanelFolder | null {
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

export function removeRequestById(collection: PanelCollection, requestId: string): boolean {
  const index = collection.requests.findIndex((item) => item.id === requestId);
  if (index >= 0) {
    collection.requests.splice(index, 1);
    return true;
  }
  return removeRequestFromFolders(collection.folders, requestId);
}

export function detachFolder(folders: PanelFolder[], id: string): PanelFolder | null {
  for (let index = 0; index < folders.length; index += 1) {
    if (folders[index].id === id) return folders.splice(index, 1)[0];
    const nested = detachFolder(folders[index].folders, id);
    if (nested) return nested;
  }
  return null;
}

export function buildTreeRows(collection: PanelCollection, collapsedFolders: string[]): TreeRow[] {
  const rows: TreeRow[] = [];
  const walk = (
    requests: PanelRequest[],
    folders: PanelFolder[],
    depth: number,
    folderId: string | null,
  ) => {
    for (const folder of folders) {
      rows.push({ kind: 'folder', folder, depth });
      if (!collapsedFolders.includes(folder.id)) {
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

export function rowKey(row: TreeRow): string {
  return row.kind === 'folder' ? row.folder.id : row.request.id;
}

export function baseName(path: string): string {
  return path.split(/[\\/]/).pop() || path;
}

export function fileStem(path: string): string {
  return baseName(path).replace(/\.json$/i, '');
}

export function migrate(settings: PanelSettings): boolean {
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

export function parseDocument(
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
