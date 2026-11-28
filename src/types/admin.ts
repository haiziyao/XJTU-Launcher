//! admin domain types.
//
// The server may return timestamps as ISO strings or Unix seconds; the page
// normalises both. Object payloads from `/status` are intentionally open-ended
// because the backend can add fields without a client release.

export type AdminTimestamp = string | number | null;

export interface AdminMe {
  studentNo: string;
  isAdmin: boolean;
}

export interface AdminUser {
  studentNo: string;
  nickname: string | null;
  createdAt: AdminTimestamp;
  lastLoginAt: AdminTimestamp;
  disabled: boolean;
  activeTokens: number;
}

export interface AdminUserPage {
  items: AdminUser[];
  total: number;
  limit: number;
  offset: number;
}

export interface AdminToken {
  tokenPrefix: string;
  createdAt: AdminTimestamp;
  expiresAt: AdminTimestamp;
  revokedAt: AdminTimestamp;
  lastUsedAt: AdminTimestamp;
}

export interface AdminTokenList {
  items: AdminToken[];
}

export interface AdminStatus {
  certificate?: Record<string, unknown>;
  disk?: Record<string, unknown>;
  memory?: Record<string, unknown>;
  mysql?: Record<string, unknown>;
  services?: Record<string, unknown>;
  rows?: Record<string, unknown>;
  uptimeSeconds?: number;
  [key: string]: unknown;
}

export interface AdminContent {
  available: boolean;
  reason?: string;
  [key: string]: unknown;
}

export interface AdminGrant {
  studentNo: string;
  grantedAt: AdminTimestamp;
  grantedBy: string | null;
}

export interface AdminGrantList {
  items: AdminGrant[];
}
