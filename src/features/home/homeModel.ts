import {
  academicWeek,
  campusDateKey,
  campusTimestamp,
  coursesForDay,
  dueInfo,
  type DueInfo,
  type ExamEntry,
} from '../../shared/domain';
import type { AppConfig, Course, LmsTodoItem, Plugin, Timetable } from '../../types';

export type GreetingPeriod =
  'lateNight' | 'earlyMorning' | 'morning' | 'noon' | 'afternoon' | 'evening' | 'night';

export interface HomeGreeting {
  period: GreetingPeriod;
  salutation: string;
  accentName: string;
  headline: string;
  subline: string;
}

const GREETING_PERIODS: {
  period: GreetingPeriod;
  test: (minutes: number) => boolean;
  salutation: string;
  subline: string;
}[] = [
  {
    period: 'lateNight',
    test: (m) => m < 5 * 60,
    salutation: '夜深了',
    subline: '早点休息，明天见',
  },
  {
    period: 'earlyMorning',
    test: (m) => m < 9 * 60,
    salutation: '清晨好',
    subline: '新的一天慢慢开始',
  },
  {
    period: 'morning',
    test: (m) => m < 11 * 60 + 30,
    salutation: '上午好',
    subline: '专注当下，节奏刚刚好',
  },
  {
    period: 'noon',
    test: (m) => m < 13 * 60 + 30,
    salutation: '中午好',
    subline: '记得好好吃饭，小憩一会儿',
  },
  {
    period: 'afternoon',
    test: (m) => m < 17 * 60 + 30,
    salutation: '下午好',
    subline: '很高兴又见到你',
  },
  {
    period: 'evening',
    test: (m) => m < 20 * 60,
    salutation: '傍晚好',
    subline: '辛苦了，给今天收个尾',
  },
  { period: 'night', test: () => true, salutation: '晚上好', subline: '夜色安静，适合整理思绪' },
];

export function resolveGreeting(
  now: Date,
  displayName: string,
  customGreeting?: string,
): HomeGreeting {
  const minutes = now.getHours() * 60 + now.getMinutes();
  const matched =
    GREETING_PERIODS.find((entry) => entry.test(minutes)) ??
    GREETING_PERIODS[GREETING_PERIODS.length - 1];
  const accentName = displayName.trim();
  const headline = accentName ? `${matched.salutation}，${accentName}` : matched.salutation;
  const custom = customGreeting?.trim();
  return {
    period: matched.period,
    salutation: matched.salutation,
    accentName,
    headline,
    subline: custom && custom !== '把校园，放在手边。' ? custom : matched.subline,
  };
}

export interface HomeTodoRow extends LmsTodoItem {
  dueAt: number | null;
  dueDateKey: string;
}

export function normalizeHomeTodos(items: LmsTodoItem[]): HomeTodoRow[] {
  return items.map((item) => {
    const at = campusTimestamp(item.end);
    const dueAt = Number.isFinite(at) ? at : null;
    return {
      ...item,
      dueAt,
      dueDateKey: dueAt != null ? campusDateKey(dueAt) : '',
    };
  });
}

export type CalendarMarkStyle = 'dots' | 'count' | 'tint';
export type CalendarDotKind = 'course' | 'todo' | 'overdue' | 'exam';
export type CalendarTintLevel = 'none' | 'course' | 'deadline' | 'overdue';

export interface CalendarDayClassification {
  courseCount: number;
  todoCount: number;
  overdueCount: number;
  examCount: number;
  totalCount: number;
  /** Plan A (recommended): compact dots under the date numeral. */
  dots: CalendarDotKind[];
  /** Plan B: top-right numeric total count. */
  badgeCount: number;
  /** Plan C: 3-tier soft tint wash. */
  tintLevel: CalendarTintLevel;
  summary: string;
}

export function classifyCalendarDay(input: {
  courses: Course[];
  todos: HomeTodoRow[];
  exams: ExamEntry[];
  nowStamp: number;
}): CalendarDayClassification {
  const courseCount = input.courses.length;
  const todoCount = input.todos.length;
  const overdueCount = input.todos.filter(
    (item) => item.state === 'overdue' || (item.dueAt != null && item.dueAt < input.nowStamp),
  ).length;
  const examCount = input.exams.length;
  const totalCount = courseCount + todoCount + examCount;

  const dots: CalendarDotKind[] = [];
  if (courseCount > 0) dots.push('course');
  if (overdueCount > 0) dots.push('overdue');
  else if (todoCount > 0) dots.push('todo');
  if (examCount > 0) dots.push('exam');

  const tintLevel: CalendarTintLevel =
    overdueCount > 0
      ? 'overdue'
      : todoCount > 0 || examCount > 0
        ? 'deadline'
        : courseCount > 0
          ? 'course'
          : 'none';

  const parts: string[] = [];
  if (courseCount > 0) parts.push(`${courseCount} 节课`);
  if (todoCount > 0) parts.push(`${todoCount} 项作业到期`);
  if (examCount > 0) parts.push(`${examCount} 场考试`);

  return {
    courseCount,
    todoCount,
    overdueCount,
    examCount,
    totalCount,
    dots,
    badgeCount: totalCount,
    tintLevel,
    summary: parts.join(' · '),
  };
}

export interface CalendarCell {
  dateKey: string;
  year: number;
  month: number;
  day: number;
  inMonth: boolean;
  isToday: boolean;
  courses: Course[];
  todos: HomeTodoRow[];
  exams: ExamEntry[];
  marks: CalendarDayClassification;
  ariaLabel: string;
}

const pad2 = (value: number) => String(value).padStart(2, '0');

export function localDateKey(date: Date): string {
  return `${date.getFullYear()}-${pad2(date.getMonth() + 1)}-${pad2(date.getDate())}`;
}

export function buildCalendarMonth(
  year: number,
  month: number,
  input: {
    now: Date;
    timetable: Timetable | null;
    timetableEnabled: boolean;
    todos: HomeTodoRow[];
    exams: ExamEntry[];
  },
): CalendarCell[] {
  const todayKey = localDateKey(input.now);
  const nowStamp = input.now.getTime();

  const todosByDate = new Map<string, HomeTodoRow[]>();
  for (const todo of input.todos) {
    if (!todo.dueDateKey) continue;
    const list = todosByDate.get(todo.dueDateKey);
    if (list) list.push(todo);
    else todosByDate.set(todo.dueDateKey, [todo]);
  }

  const examsByDate = new Map<string, ExamEntry[]>();
  for (const exam of input.exams) {
    if (exam.start == null) continue;
    const key = campusDateKey(exam.start);
    if (!key) continue;
    const list = examsByDate.get(key);
    if (list) list.push(exam);
    else examsByDate.set(key, [exam]);
  }

  const firstDay = new Date(year, month - 1, 1);
  const leading = (firstDay.getDay() + 6) % 7;
  const daysInMonth = new Date(year, month, 0).getDate();
  const totalSlots = Math.ceil((leading + daysInMonth) / 7) * 7;

  const cells: CalendarCell[] = [];
  for (let index = 0; index < totalSlots; index += 1) {
    const dayDate = new Date(year, month - 1, 1 - leading + index);
    const cellYear = dayDate.getFullYear();
    const cellMonth = dayDate.getMonth() + 1;
    const cellDay = dayDate.getDate();
    const dateKey = `${cellYear}-${pad2(cellMonth)}-${pad2(cellDay)}`;
    const inMonth = cellYear === year && cellMonth === month;

    const courses =
      input.timetable && input.timetableEnabled ? coursesForDay(input.timetable, dayDate) : [];
    const todos = (todosByDate.get(dateKey) ?? [])
      .slice()
      .sort((a, b) => (a.dueAt ?? Infinity) - (b.dueAt ?? Infinity));
    const exams = (examsByDate.get(dateKey) ?? [])
      .slice()
      .sort((a, b) => (a.start ?? Infinity) - (b.start ?? Infinity));

    const marks = classifyCalendarDay({ courses, todos, exams, nowStamp });
    const isToday = dateKey === todayKey;
    const labelParts = [`${cellMonth}月${cellDay}日`];
    if (isToday) labelParts.push('今天');
    if (marks.summary) labelParts.push(marks.summary);

    cells.push({
      dateKey,
      year: cellYear,
      month: cellMonth,
      day: cellDay,
      inMonth,
      isToday,
      courses,
      todos,
      exams,
      marks,
      ariaLabel: labelParts.join('，'),
    });
  }
  return cells;
}

export type DockPalette =
  'blue' | 'coral' | 'pink' | 'teal' | 'amber' | 'ink' | 'indigo' | 'emerald';

export type DockIconKind =
  'timetable' | 'todo' | 'drive' | 'community' | 'reservations' | 'library' | 'workbench' | 'agent';

export interface SpatialDockItem {
  id: string;
  label: string;
  routeId: string;
  campusSection?: string;
  iconName: string;
  iconKind: DockIconKind;
  glyphKey: string;
  palette: DockPalette;
  badge?: string;
  badgeTone?: 'accent' | 'danger' | 'warning';
}

export interface SpatialDockBadges {
  todayCourseCount: number;
  todoCount: number;
  overdueTodoCount: number;
}

/**
 * Maps real enabled plugins & core routes into the floating unboxed dock row
 * beneath the protagonist hero card (capped at 6-7 crisp tiles).
 */
export function buildSpatialDock(
  plugins: Plugin[],
  config: AppConfig,
  badges: SpatialDockBadges,
): SpatialDockItem[] {
  const disabled = new Set(config.disabledPlugins);
  const byId = new Map(plugins.filter((p) => !disabled.has(p.id)).map((p) => [p.id, p]));
  const items: SpatialDockItem[] = [];

  const timetablePlugin = byId.get('cn.xjtu.timetable');
  if (timetablePlugin) {
    items.push({
      id: timetablePlugin.id,
      label: timetablePlugin.name,
      routeId: timetablePlugin.id,
      iconName: `plugin.${timetablePlugin.id}`,
      iconKind: 'timetable',
      glyphKey: timetablePlugin.icon || 'calendar',
      palette: 'blue',
      badge: badges.todayCourseCount > 0 ? String(badges.todayCourseCount) : undefined,
      badgeTone: 'accent',
    });
  }

  const campusPlugin = byId.get('cn.xjtu.campus');
  if (campusPlugin) {
    items.push({
      id: campusPlugin.id,
      label: '思源待办',
      routeId: campusPlugin.id,
      campusSection: 'todo',
      iconName: `plugin.${campusPlugin.id}`,
      iconKind: 'todo',
      glyphKey: 'route',
      palette: 'coral',
      badge:
        badges.todoCount > 0
          ? badges.todoCount > 99
            ? '99+'
            : String(badges.todoCount)
          : undefined,
      badgeTone: badges.overdueTodoCount > 0 ? 'danger' : 'warning',
    });
  }

  const drivePlugin = byId.get('cn.xjtu.lms-drive');
  if (drivePlugin) {
    items.push({
      id: drivePlugin.id,
      label: drivePlugin.name,
      routeId: drivePlugin.id,
      iconName: `plugin.${drivePlugin.id}`,
      iconKind: 'drive',
      glyphKey: drivePlugin.icon || 'hard-drive',
      palette: 'pink',
    });
  } else {
    items.push({
      id: 'community',
      label: '社区广场',
      routeId: 'community',
      iconName: 'nav.community',
      iconKind: 'community',
      glyphKey: 'community',
      palette: 'pink',
    });
  }

  const reservationsPlugin = byId.get('cn.xjtu.campus-reservations');
  if (reservationsPlugin) {
    items.push({
      id: reservationsPlugin.id,
      label: reservationsPlugin.name,
      routeId: reservationsPlugin.id,
      iconName: `plugin.${reservationsPlugin.id}`,
      iconKind: 'reservations',
      glyphKey: reservationsPlugin.icon || 'calendar-check',
      palette: 'teal',
    });
  }

  const libraryPlugin = byId.get('cn.xjtu.library');
  if (libraryPlugin) {
    items.push({
      id: libraryPlugin.id,
      label: libraryPlugin.name,
      routeId: libraryPlugin.id,
      iconName: `plugin.${libraryPlugin.id}`,
      iconKind: 'library',
      glyphKey: libraryPlugin.icon || 'library',
      palette: 'amber',
    });
  }

  if (config.agentSidebarVisible) {
    items.push({
      id: 'agent',
      label: 'Agent',
      routeId: 'agent',
      iconName: 'nav.agent',
      iconKind: 'agent',
      glyphKey: 'agent',
      palette: 'ink',
    });
  }

  return items;
}

export interface UrgentDeadlineItem {
  key: string;
  kind: 'todo' | 'exam';
  title: string;
  subtitle: string;
  due: DueInfo;
  campusSection: 'todo' | 'exams';
}

export function selectUrgentDeadline(
  todos: HomeTodoRow[],
  exams: ExamEntry[],
  now: Date,
): UrgentDeadlineItem | null {
  const nowStamp = now.getTime();
  const candidates: (UrgentDeadlineItem & { sortAt: number })[] = [];

  for (const todo of todos) {
    candidates.push({
      key: `todo:${todo.id}`,
      kind: 'todo',
      title: todo.title,
      subtitle: todo.course || '思源学堂作业',
      due: dueInfo(todo.dueAt, nowStamp),
      campusSection: 'todo',
      sortAt: todo.dueAt ?? Number.MAX_SAFE_INTEGER,
    });
  }

  for (const exam of exams) {
    if (exam.ended) continue;
    const place = [exam.location, exam.seat ? `${exam.seat}座` : ''].filter(Boolean).join(' · ');
    candidates.push({
      key: `exam:${exam.course}:${exam.dateLabel}`,
      kind: 'exam',
      title: `${exam.course}（考试）`,
      subtitle: place || exam.dateLabel,
      due: dueInfo(exam.start, nowStamp),
      campusSection: 'exams',
      sortAt: exam.start ?? Number.MAX_SAFE_INTEGER - 1,
    });
  }

  candidates.sort((a, b) => a.sortAt - b.sortAt);
  return candidates[0] ?? null;
}

export interface SemesterProgressInfo {
  week: number;
  totalWeeks: number;
  percent: number;
  label: string;
}

/**
 * Computes real teaching week and semester completion percent from the synced
 * timetable's startDate and endDate. Returns null when dates are absent/invalid.
 */
export function computeSemesterProgress(
  timetable: Timetable | null,
  now: Date,
): SemesterProgressInfo | null {
  if (!timetable?.startDate) return null;
  const week = academicWeek(timetable.startDate, now);
  if (!Number.isFinite(week) || week < 1) return null;

  let totalWeeks = 18;
  if (timetable.endDate) {
    const endParts = timetable.endDate.slice(0, 10).split('-').map(Number);
    if (endParts.length === 3 && endParts.every(Number.isFinite)) {
      const endDate = new Date(endParts[0], endParts[1] - 1, endParts[2]);
      const span = academicWeek(timetable.startDate, endDate);
      if (Number.isFinite(span) && span >= 1 && span <= 30) totalWeeks = span;
    }
  }
  const percent = Math.max(0, Math.min(100, Math.round((week / totalWeeks) * 100)));
  return {
    week,
    totalWeeks,
    percent,
    label: `第 ${week} / ${totalWeeks} 周`,
  };
}
