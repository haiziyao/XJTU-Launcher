import { describe, expect, it } from 'vitest';
import {
  contentRows,
  flattenStatus,
  formatStatusValue,
  formatTime,
  formatUptime,
  isStudentNo,
  parseAdminTime,
  statusGroups,
} from './format';

describe('admin formatting', () => {
  it('accepts only digit student numbers', () => {
    expect(isStudentNo('2244113205')).toBe(true);
    expect(isStudentNo(' 0224 ')).toBe(true);
    for (const bad of ['', '2244/113205', 'abcd', '123']) {
      expect(isStudentNo(bad)).toBe(false);
    }
  });

  it('parses Unix seconds, milliseconds and ISO strings', () => {
    expect(parseAdminTime(1_700_000_000)?.getTime()).toBe(1_700_000_000_000);
    expect(parseAdminTime(1_700_000_000_000)?.getTime()).toBe(1_700_000_000_000);
    expect(parseAdminTime('1700000000')?.getTime()).toBe(1_700_000_000_000);
    expect(parseAdminTime('2026-01-02T03:04:05Z')?.getTime()).toBe(Date.UTC(2026, 0, 2, 3, 4, 5));
    expect(parseAdminTime(null)).toBeNull();
    expect(parseAdminTime('')).toBeNull();
    expect(parseAdminTime('not a date')).toBeNull();
    expect(parseAdminTime(0)).toBeNull();
  });

  it('keeps missing values visible and never hides raw input', () => {
    expect(formatTime(null)).toBe('—');
    expect(formatTime(undefined)).toBe('—');
    expect(formatTime('not a date')).toBe('not a date');
    expect(formatTime(1_700_000_000)).not.toBe('—');
  });

  it('formats uptime in the largest useful unit pair', () => {
    expect(formatUptime(undefined)).toBe('—');
    expect(formatUptime(-1)).toBe('—');
    expect(formatUptime(42)).toBe('42 秒');
    expect(formatUptime(125)).toBe('2 分 5 秒');
    expect(formatUptime(3_725)).toBe('1 小时 2 分');
    expect(formatUptime(90_061)).toBe('1 天 1 小时');
  });

  it('renders scalar, boolean and list status values', () => {
    expect(formatStatusValue(null)).toBe('—');
    expect(formatStatusValue(true)).toBe('是');
    expect(formatStatusValue(false)).toBe('否');
    expect(formatStatusValue(12)).toBe('12');
    expect(formatStatusValue('  ')).toBe('—');
    expect(formatStatusValue(['a', 1])).toBe('a、1');
    expect(formatStatusValue([])).toBe('—');
  });

  it('flattens nested status objects into labelled rows', () => {
    expect(
      flattenStatus({
        certificate: { daysRemaining: 30 },
        connected: true,
      }),
    ).toEqual([
      { label: 'certificate · daysRemaining', value: '30' },
      { label: 'connected', value: '是' },
    ]);
  });

  it('groups top-level status keys and special-cases uptime', () => {
    const groups = statusGroups({
      certificate: { daysRemaining: 30 },
      mysql: { connected: true },
      uptimeSeconds: 90_061,
    });
    expect(groups.map((group) => group.title)).toEqual(['证书', 'MySQL', '运行时长']);
    expect(groups[2].rows).toEqual([{ label: '已运行', value: '1 天 1 小时' }]);
  });

  it('turns the content payload into rows', () => {
    expect(contentRows(null)).toEqual([]);
    expect(contentRows({ available: false, reason: '内容服务未部署' })).toEqual([
      { label: '可用', value: '否' },
      { label: '原因', value: '内容服务未部署' },
    ]);
  });
});
