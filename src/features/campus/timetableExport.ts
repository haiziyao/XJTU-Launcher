//! Timetable export: plain text and CSV only.
//!
//! The semester grid stores weekday + section numbers, not clock times. This
//! module therefore never writes a start/end time and never invents one; a
//! calendar (ICS) export would need a real school period table first.

import { save } from '@tauri-apps/plugin-dialog';
import { bridge } from '../../shared/bridge';
import { formatWeeks } from '../../shared/domain';
import type { Course, Timetable } from '../../types';

export type TimetableExportFormat = 'text' | 'csv';

const WEEKDAYS = ['', '周一', '周二', '周三', '周四', '周五', '周六', '周日'];

export interface TimetableExportOptions {
  /** Include courses hidden on the grid. Defaults to false. */
  includeHidden?: boolean;
  /** Prefix CSV with a UTF-8 BOM so Excel reads Chinese correctly. Default true. */
  bom?: boolean;
}

export interface TimetableExportRow {
  course: string;
  teacher: string;
  location: string;
  day: string;
  section: string;
  weeks: string;
}

function section(course: Course): string {
  return course.start === course.end ? String(course.start) : `${course.start}-${course.end}`;
}

function sortedCourses(timetable: Timetable, options: TimetableExportOptions): Course[] {
  const courses = options.includeHidden
    ? [...timetable.courses, ...(timetable.hidden ?? [])]
    : [...timetable.courses];
  return courses.sort(
    (a, b) =>
      a.day - b.day ||
      a.start - b.start ||
      a.end - b.end ||
      a.name.localeCompare(b.name, 'zh-Hans-CN'),
  );
}

/** One row per course occurrence, in the column order used by both formats. */
export function timetableRows(
  timetable: Timetable,
  options: TimetableExportOptions = {},
): TimetableExportRow[] {
  return sortedCourses(timetable, options).map((course) => ({
    course: course.name,
    teacher: course.teacher,
    location: course.location,
    day: WEEKDAYS[course.day] ?? `星期${course.day}`,
    section: section(course),
    weeks: formatWeeks(course.weeks),
  }));
}

const HEADER: readonly (keyof TimetableExportRow)[] = [
  'course',
  'teacher',
  'location',
  'day',
  'section',
  'weeks',
];
const HEADER_LABELS: Record<keyof TimetableExportRow, string> = {
  course: '课程',
  teacher: '教师',
  location: '地点',
  day: '星期',
  section: '节次',
  weeks: '周次',
};

/** Tab-separated text: header plus one line per course. */
export function timetableText(timetable: Timetable, options: TimetableExportOptions = {}): string {
  const rows = timetableRows(timetable, options);
  const lines = [HEADER.map((key) => HEADER_LABELS[key]).join('\t')];
  for (const row of rows) lines.push(HEADER.map((key) => row[key]).join('\t'));
  return `${lines.join('\n')}\n`;
}

function csvCell(value: string): string {
  return `"${value.replace(/"/g, '""')}"`;
}

/** RFC 4180 CSV with CRLF line endings and an optional UTF-8 BOM. */
export function timetableCsv(timetable: Timetable, options: TimetableExportOptions = {}): string {
  const rows = timetableRows(timetable, options);
  const lines = [HEADER.map((key) => csvCell(HEADER_LABELS[key])).join(',')];
  for (const row of rows) lines.push(HEADER.map((key) => csvCell(row[key])).join(','));
  const body = `${lines.join('\r\n')}\r\n`;
  return options.bom === false ? body : `\uFEFF${body}`;
}

/** A safe file name; the semester is the only user-visible variation. */
export function timetableFileName(timetable: Timetable, format: TimetableExportFormat): string {
  const base = (timetable.semester || '课程表')
    .replace(/[\\/:*?"<>|]/g, '-')
    .replace(/\s+/g, ' ')
    .trim();
  const prefix = base || '课程表';
  return `${prefix}-课表.${format === 'csv' ? 'csv' : 'txt'}`;
}

export function timetableExportContent(
  timetable: Timetable,
  format: TimetableExportFormat,
  options: TimetableExportOptions = {},
): string {
  return format === 'csv' ? timetableCsv(timetable, options) : timetableText(timetable, options);
}

function base64Utf8(text: string): string {
  const bytes = new TextEncoder().encode(text);
  const chunks: string[] = [];
  // Keep each spread small enough for `String.fromCharCode`.
  for (let offset = 0; offset < bytes.length; offset += 0x8000) {
    chunks.push(String.fromCharCode(...bytes.subarray(offset, offset + 0x8000)));
  }
  return btoa(chunks.join(''));
}

/**
 * Opens the system save dialog and writes the export through the existing
 * `save_export` command. Resolves to the chosen absolute path, or `null` when
 * the user cancels.
 */
export async function saveTimetableExport(
  timetable: Timetable,
  format: TimetableExportFormat,
  options: TimetableExportOptions = {},
): Promise<string | null> {
  const name = timetableFileName(timetable, format);
  const target = await save({
    defaultPath: await bridge.saveTarget(name),
    filters: [
      {
        name: format === 'csv' ? 'CSV 表格' : '文本文件',
        extensions: [format === 'csv' ? 'csv' : 'txt'],
      },
    ],
  });
  if (!target) return null;
  const content = timetableExportContent(timetable, format, options);
  await bridge.saveExport(target, base64Utf8(content));
  return target;
}
