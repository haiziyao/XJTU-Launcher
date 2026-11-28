//! Formatting helpers for the admin page.
//
// The ApiHub contract returns timestamps as ISO strings or Unix seconds and
// service status as open-ended objects, so these helpers keep the template
// free of defensive type checks and stay unit-testable.
import type { AdminContent, AdminStatus, AdminTimestamp } from '../../types';

export interface StatusEntry {
  label: string;
  value: string;
}

export interface StatusGroup {
  key: string;
  title: string;
  rows: StatusEntry[];
}

const STATUS_TITLES: Record<string, string> = {
  certificate: '证书',
  disk: '磁盘',
  memory: '内存',
  mysql: 'MySQL',
  services: '服务',
  rows: '数据量',
};

/** Student numbers are 4–32 digits; reject anything that could alter a path. */
export function isStudentNo(value: string): boolean {
  return /^\d{4,32}$/.test(value.trim());
}

export function parseAdminTime(value: AdminTimestamp | undefined): Date | null {
  if (value === null || value === undefined || value === '') return null;
  if (typeof value === 'number') {
    if (!Number.isFinite(value) || value <= 0) return null;
    return new Date(value < 1e12 ? value * 1000 : value);
  }
  const text = value.trim();
  if (!text) return null;
  if (/^\d+$/.test(text)) {
    const numeric = Number(text);
    if (!Number.isFinite(numeric) || numeric <= 0) return null;
    return new Date(numeric < 1e12 ? numeric * 1000 : numeric);
  }
  const parsed = new Date(text);
  return Number.isNaN(parsed.getTime()) ? null : parsed;
}

export function formatTime(value: AdminTimestamp | undefined): string {
  if (value === null || value === undefined || value === '') return '—';
  const date = parseAdminTime(value);
  // Keep an unparseable value visible instead of hiding what the server sent.
  if (!date) return String(value);
  return date.toLocaleString('zh-CN', { hour12: false });
}

export function formatUptime(seconds: number | undefined): string {
  if (seconds === undefined || !Number.isFinite(seconds) || seconds < 0) return '—';
  const total = Math.floor(seconds);
  const days = Math.floor(total / 86400);
  const hours = Math.floor((total % 86400) / 3600);
  const minutes = Math.floor((total % 3600) / 60);
  if (days > 0) return `${days} 天 ${hours} 小时`;
  if (hours > 0) return `${hours} 小时 ${minutes} 分`;
  if (minutes > 0) return `${minutes} 分 ${total % 60} 秒`;
  return `${total} 秒`;
}

export function formatStatusValue(value: unknown): string {
  if (value === null || value === undefined) return '—';
  if (typeof value === 'boolean') return value ? '是' : '否';
  if (typeof value === 'number') return Number.isFinite(value) ? String(value) : '—';
  if (typeof value === 'string') return value.trim() || '—';
  if (Array.isArray(value)) {
    return value.length ? value.map(formatStatusValue).join('、') : '—';
  }
  if (typeof value === 'object') return JSON.stringify(value);
  return String(value);
}

/** Flattens nested status objects into `parent · child` label/value rows. */
export function flattenStatus(value: unknown, prefix = ''): StatusEntry[] {
  if (value && typeof value === 'object' && !Array.isArray(value)) {
    const entries = Object.entries(value as Record<string, unknown>);
    if (!entries.length) return [{ label: prefix || '值', value: '—' }];
    return entries.flatMap(([key, item]) => {
      const label = prefix ? `${prefix} · ${key}` : key;
      if (item && typeof item === 'object' && !Array.isArray(item)) {
        return flattenStatus(item, label);
      }
      return [{ label, value: formatStatusValue(item) }];
    });
  }
  return [{ label: prefix || '值', value: formatStatusValue(value) }];
}

export function statusGroups(status: AdminStatus | null | undefined): StatusGroup[] {
  if (!status) return [];
  return Object.entries(status).map(([key, value]) => {
    if (key === 'uptimeSeconds') {
      const seconds = typeof value === 'number' ? value : Number(value);
      return {
        key,
        title: '运行时长',
        rows: [{ label: '已运行', value: formatUptime(seconds) }],
      };
    }
    return {
      key,
      title: STATUS_TITLES[key] ?? key,
      rows: flattenStatus(value),
    };
  });
}

export function contentRows(content: AdminContent | null | undefined): StatusEntry[] {
  if (!content) return [];
  const rows: StatusEntry[] = [{ label: '可用', value: content.available ? '是' : '否' }];
  if (content.reason) rows.push({ label: '原因', value: content.reason });
  for (const [key, value] of Object.entries(content)) {
    if (key === 'available' || key === 'reason') continue;
    rows.push(...flattenStatus(value, key));
  }
  return rows;
}
