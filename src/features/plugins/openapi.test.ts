import { describe, expect, it } from 'vitest';
import { CAMPUS_MARKER, openApiDocument, openApiRequests } from './openapi';

const doc = {
  openapi: '3.1.0',
  info: { title: 'XJTU-ApiHub 认证接口', version: '1' },
  servers: [{ url: 'https://api.xjtu-launcher.cn' }],
  paths: {
    '/api/auth/register/lookup': {
      post: {
        summary: '注册前按完整学号查询昵称',
        requestBody: { $ref: '#/components/requestBodies/LookupNicknameRequest' },
      },
    },
    '/api/auth/register': {
      post: {
        summary: '核验校园身份并注册社区账号',
        requestBody: { $ref: '#/components/requestBodies/RegisterRequest' },
      },
    },
    '/api/auth/login': {
      post: {
        summary: '核验校园身份并登录社区账号',
        requestBody: { $ref: '#/components/requestBodies/LoginRequest' },
      },
    },
    '/api-test/auth/login': {
      post: {
        summary: '核验校园身份并登录社区账号（联调）',
        requestBody: { $ref: '#/components/requestBodies/LoginRequest' },
      },
    },
    '/api-test/index': {
      get: { summary: '获取首页信息（联调，需要登录）', security: [{ bearerAuth: [] }] },
    },
    '/api/index': {
      get: { summary: '获取首页信息（需要登录）', security: [{ bearerAuth: [] }] },
    },
    '/api/me': {
      get: { summary: '获取当前登录账号', security: [{ bearerAuth: [] }] },
    },
  },
  components: {
    requestBodies: {
      LookupNicknameRequest: {
        content: {
          'application/json': {
            schema: {
              type: 'object',
              properties: { studentNo: { $ref: '#/components/schemas/StudentNo' } },
            },
            example: { studentNo: '0123456789' },
          },
        },
      },
      RegisterRequest: {
        content: {
          'application/json': {
            schema: {
              type: 'object',
              properties: {
                studentNo: { $ref: '#/components/schemas/StudentNo' },
                campusCredential: { type: 'string' },
                privacyAccepted: { type: 'boolean', const: true },
                nickname: { type: 'string' },
              },
            },
          },
        },
      },
      LoginRequest: {
        content: {
          'application/json': {
            schema: {
              type: 'object',
              properties: {
                studentNo: { $ref: '#/components/schemas/StudentNo' },
                campusCredential: { type: 'string' },
              },
            },
            example: { studentNo: '0123456789', campusCredential: '<校园凭证>' },
          },
        },
      },
    },
    schemas: { StudentNo: { type: 'string' } },
  },
};

describe('openApiRequests', () => {
  it('builds every operation against the document server', () => {
    const requests = openApiRequests(doc);
    expect(requests).toHaveLength(7);
    expect(requests.map((request) => request.url)).toContain('https://api.xjtu-launcher.cn/api/me');
  });

  it('uses the content-level example when the schema has none', () => {
    const lookup = openApiRequests(doc).find((request) =>
      request.url.endsWith('/api/auth/register/lookup'),
    );
    expect(JSON.parse(lookup?.body ?? '{}')).toEqual({ studentNo: '0123456789' });
  });

  it('replaces doc placeholders with the campus marker in auth bodies', () => {
    const requests = openApiRequests(doc);
    for (const suffix of ['/api/auth/login', '/api/auth/register']) {
      const request = requests.find((item) => item.url.endsWith(suffix));
      expect(JSON.parse(request?.body ?? '{}').campusCredential).toBe(CAMPUS_MARKER);
    }
    const register = requests.find((item) => item.url.endsWith('/api/auth/register'));
    expect(JSON.parse(register?.body ?? '{}').privacyAccepted).toBe(true);
  });

  it('adds bearer auth only to protected operations', () => {
    const requests = openApiRequests(doc);
    const me = requests.find((request) => request.url.endsWith('/api/me'));
    expect(me?.headers).toEqual([{ key: 'Authorization', value: 'Bearer {{accessToken}}' }]);
    const lookup = requests.find((request) => request.url.endsWith('/lookup'));
    expect(lookup?.headers).toEqual([]);
  });

  it('captures the token from production login only', () => {
    const requests = openApiRequests(doc);
    expect(requests.find((item) => item.url.endsWith('/api/auth/login'))?.captureToken).toBe(true);
    expect(requests.find((item) => item.url.endsWith('/api-test/auth/login'))?.captureToken).toBe(
      false,
    );
  });

  it('groups tagged operations into folders', () => {
    const tagged = structuredClone(doc) as any;
    tagged.paths['/api/auth/login'].post.tags = ['认证'];
    const parsed = openApiDocument(tagged, 'fallback');
    expect(parsed.folders).toHaveLength(1);
    expect(parsed.folders[0].name).toBe('认证');
    expect(parsed.folders[0].requests).toHaveLength(1);
    expect(parsed.requests).toHaveLength(6);
  });

  it('keeps ids stable so a doc refresh preserves the selection', () => {
    const first = openApiRequests(doc).map((request) => request.id);
    const second = openApiRequests(doc).map((request) => request.id);
    expect(second).toEqual(first);
  });
});
