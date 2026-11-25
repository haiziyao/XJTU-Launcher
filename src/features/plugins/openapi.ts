import type { PanelFolder, PanelHeader, PanelRequest } from '../../types';

export const DEFAULT_BASE = 'https://api.xjtu-launcher.cn';
export const CAMPUS_MARKER = '{{campusCredential}}';
export const ACCESS_MARKER = '{{accessToken}}';

/** Follow `$ref` entries inside a local OpenAPI document. */
function resolveRef(doc: Record<string, unknown>, schema: unknown): Record<string, unknown> | null {
  if (!schema || typeof schema !== 'object') return null;
  const value = schema as Record<string, unknown>;
  const ref = value.$ref;
  if (typeof ref === 'string' && ref.startsWith('#/')) {
    let node: unknown = doc;
    for (const part of ref.slice(2).split('/')) {
      if (!node || typeof node !== 'object') return null;
      node = (node as Record<string, unknown>)[part];
    }
    return resolveRef(doc, node);
  }
  if (Array.isArray(value.allOf)) {
    const merged: Record<string, unknown> = { type: 'object', properties: {} };
    for (const item of value.allOf) {
      const resolved = resolveRef(doc, item);
      if (resolved?.properties && typeof resolved.properties === 'object') {
        Object.assign(merged.properties as Record<string, unknown>, resolved.properties);
      }
    }
    return merged;
  }
  return value;
}

/** Build a JSON body skeleton from an OpenAPI schema. */
export function bodyFromSchema(doc: Record<string, unknown>, schema: unknown): string {
  const resolved = resolveRef(doc, schema);
  if (!resolved) return '';
  const example = resolved.example;
  if (example !== undefined) return JSON.stringify(example, null, 2);
  const properties =
    resolved.properties && typeof resolved.properties === 'object'
      ? (resolved.properties as Record<string, unknown>)
      : null;
  if (!properties) return '';
  const payload: Record<string, unknown> = {};
  for (const [key, raw] of Object.entries(properties)) {
    const property = resolveRef(doc, raw) ?? {};
    if (property.example !== undefined) {
      payload[key] = property.example;
      continue;
    }
    if (key === 'campusCredential') {
      payload[key] = CAMPUS_MARKER;
      continue;
    }
    switch (property.type) {
      case 'boolean':
        payload[key] = property.default ?? true;
        break;
      case 'integer':
      case 'number':
        payload[key] = property.default ?? 0;
        break;
      default:
        payload[key] = property.default ?? '';
    }
  }
  return JSON.stringify(payload, null, 2);
}

/**
 * Turn an OpenAPI 3 document into debuggable requests. Runtime parsing keeps the
 * panel in sync with a doc file without rebuilding the app.
 */
interface ParsedOperation {
  request: PanelRequest;
  tag: string;
}

function parseOperations(
  doc: Record<string, unknown>,
  fallbackBase = DEFAULT_BASE,
): ParsedOperation[] {
  const paths = doc.paths;
  if (!paths || typeof paths !== 'object') return [];
  const servers = Array.isArray(doc.servers) ? doc.servers : [];
  const first = servers[0] as Record<string, unknown> | undefined;
  const base = (typeof first?.url === 'string' ? first.url : fallbackBase).replace(/\/+$/, '');
  const globalSecurity = Array.isArray(doc.security) ? doc.security : [];
  const result: ParsedOperation[] = [];
  for (const [path, rawItem] of Object.entries(paths as Record<string, unknown>)) {
    if (!rawItem || typeof rawItem !== 'object') continue;
    const item = rawItem as Record<string, unknown>;
    for (const method of ['get', 'post', 'put', 'patch', 'delete']) {
      const operation = item[method];
      if (!operation || typeof operation !== 'object') continue;
      const op = operation as Record<string, unknown>;
      const headers: PanelHeader[] = [];
      if (Array.isArray(op.parameters)) {
        for (const raw of op.parameters as Record<string, unknown>[]) {
          const parameter = resolveRef(doc, raw);
          if (parameter?.in !== 'header' || typeof parameter.name !== 'string') continue;
          headers.push({
            key: parameter.name,
            value: String(parameter.example ?? parameter.default ?? ''),
          });
        }
      }
      const security = Array.isArray(op.security) ? op.security : globalSecurity;
      if (
        security.some(
          (entry) => entry && typeof entry === 'object' && 'bearerAuth' in (entry as object),
        ) &&
        !headers.some((header) => header.key.toLowerCase() === 'authorization')
      ) {
        headers.push({ key: 'Authorization', value: `Bearer ${ACCESS_MARKER}` });
      }
      let body = '';
      const requestBody = resolveRef(doc, op.requestBody);
      const content =
        requestBody?.content && typeof requestBody.content === 'object'
          ? (requestBody.content as Record<string, unknown>)
          : null;
      const json = content?.['application/json'] as Record<string, unknown> | undefined;
      if (json?.schema) {
        body =
          json.example !== undefined
            ? JSON.stringify(json.example, null, 2)
            : bodyFromSchema(doc, json.schema);
      }
      const test = path.startsWith('/api-test/');
      const login = path.endsWith('/auth/login');
      const register = path.endsWith('/auth/register');
      if (login || register) {
        // Both flows carry the campus token in the body; the runtime injects it.
        let payload: Record<string, unknown> = {};
        try {
          payload = body ? (JSON.parse(body) as Record<string, unknown>) : {};
        } catch {
          payload = {};
        }
        // Doc examples carry a placeholder such as "<校园凭证>"; always rebuild
        // the marker so the runtime can inject the real token.
        payload.campusCredential = CAMPUS_MARKER;
        body = JSON.stringify(payload, null, 2);
      }
      const tags = Array.isArray(op.tags) ? op.tags : [];
      result.push({
        request: {
          id: `openapi:${method}:${path}`,
          name: String(op.summary ?? op.operationId ?? `${method.toUpperCase()} ${path}`),
          method: method.toUpperCase(),
          url: `${base}${path}`,
          headers,
          body,
          captureToken: login && !test,
        },
        tag: typeof tags[0] === 'string' ? tags[0] : '',
      });
    }
  }
  return result;
}

export function openApiRequests(
  doc: Record<string, unknown>,
  fallbackBase = DEFAULT_BASE,
): PanelRequest[] {
  return parseOperations(doc, fallbackBase).map((operation) => operation.request);
}

/** Groups operations by their first OpenAPI tag so imported docs keep folders. */
export function openApiDocument(
  doc: Record<string, unknown>,
  fallbackName = DEFAULT_BASE,
): { name: string; requests: PanelRequest[]; folders: PanelFolder[] } {
  const info = doc.info as Record<string, unknown> | undefined;
  const folders = new Map<string, PanelFolder>();
  const requests: PanelRequest[] = [];
  for (const operation of parseOperations(doc)) {
    if (!operation.tag) {
      requests.push(operation.request);
      continue;
    }
    let folder = folders.get(operation.tag);
    if (!folder) {
      folder = {
        id: `tag:${operation.tag}`,
        name: operation.tag,
        requests: [],
        folders: [],
      };
      folders.set(operation.tag, folder);
    }
    folder.requests.push(operation.request);
  }
  return {
    name: `OpenAPI · ${String(info?.title ?? fallbackName)}`,
    requests,
    folders: [...folders.values()],
  };
}
