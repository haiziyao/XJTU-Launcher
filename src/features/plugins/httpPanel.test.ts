// @vitest-environment jsdom
import { describe, expect, it } from 'vitest';
import { canPersistSettings, requestChanged } from './HttpPanelView.vue';
import type { PanelRequest } from '../../types';

function request(overrides: Partial<PanelRequest> = {}): PanelRequest {
  return {
    id: 'req-1',
    name: '登录',
    method: 'POST',
    url: 'https://example.test/api/auth/login',
    headers: [{ key: 'Cookie', value: '{{lmsCookie}}' }],
    body: '{}',
    captureToken: false,
    ...overrides,
  };
}

describe('http panel settings persistence', () => {
  it('does not persist before the stored settings loaded', () => {
    expect(canPersistSettings(false)).toBe(false);
  });

  it('persists after a successful load', () => {
    expect(canPersistSettings(true)).toBe(true);
  });
});

describe('http panel draft comparison', () => {
  it('treats a missing followRedirects the same as its true default', () => {
    const stored = request();
    const draft = { ...request(), followRedirects: true };
    expect(requestChanged(stored, draft)).toBe(false);
  });

  it('detects an edited url or header', () => {
    expect(requestChanged(request(), request({ url: 'https://example.test/api/me' }))).toBe(true);
    expect(
      requestChanged(
        request(),
        request({ headers: [{ key: 'Authorization', value: 'Bearer {{accessToken}}' }] }),
      ),
    ).toBe(true);
  });

  it('does not report a change when there is no draft', () => {
    expect(requestChanged(request(), null)).toBe(false);
    expect(requestChanged(null, request())).toBe(false);
  });
});
