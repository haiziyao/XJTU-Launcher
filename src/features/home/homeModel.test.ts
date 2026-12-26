import { describe, expect, it } from 'vitest';
import { defaultConfig, examEntries } from '../../shared/domain';
import type { LmsTodoItem, Plugin, Timetable } from '../../types';
import {
  buildCalendarMonth,
  buildSpatialDock,
  classifyCalendarDay,
  computeSemesterProgress,
  normalizeHomeTodos,
  resolveGreeting,
  selectUrgentDeadline,
} from './homeModel';

function makePlugin(id: string, name: string, pageType: Plugin['page']['type'], icon = ''): Plugin {
  return {
    schemaVersion: 1,
    id,
    name,
    version: '0.1.0',
    category: 'campus',
    author: 'test',
    license: 'MIT',
    credits: '',
    description: `${name}说明`,
    details: '',
    enabledByDefault: true,
    icon,
    page: { type: pageType } as Plugin['page'],
    widget: false,
  };
}

describe('resolveGreeting', () => {
  it('picks time-of-day greetings across all periods', () => {
    expect(resolveGreeting(new Date(2026, 11, 10, 2, 15), '林同学').period).toBe('lateNight');
    expect(resolveGreeting(new Date(2026, 11, 10, 2, 15), '林同学').headline).toBe(
      '夜深了，林同学',
    );
    expect(resolveGreeting(new Date(2026, 11, 10, 7, 30), '林同学').period).toBe('earlyMorning');
    expect(resolveGreeting(new Date(2026, 11, 10, 10, 0), '林同学').period).toBe('morning');
    expect(resolveGreeting(new Date(2026, 11, 10, 12, 10), '林同学').period).toBe('noon');
    expect(resolveGreeting(new Date(2026, 11, 10, 15, 45), '林同学').period).toBe('afternoon');
    expect(resolveGreeting(new Date(2026, 11, 10, 18, 20), '林同学').period).toBe('evening');
    expect(resolveGreeting(new Date(2026, 11, 10, 21, 5), '林同学').period).toBe('night');
  });

  it('handles unnamed users and custom greetings cleanly', () => {
    const guest = resolveGreeting(new Date(2026, 11, 10, 14, 0), '');
    expect(guest.headline).toBe('下午好');
    expect(guest.accentName).toBe('');
    expect(guest.subline).toBe('很高兴又见到你');

    const withDefault = resolveGreeting(
      new Date(2026, 11, 10, 14, 0),
      '小交',
      '把校园，放在手边。',
    );
    expect(withDefault.subline).toBe('很高兴又见到你');

    const withCustom = resolveGreeting(new Date(2026, 11, 10, 14, 0), '小交', '今天也要开心学习');
    expect(withCustom.subline).toBe('今天也要开心学习');
  });
});

describe('classifyCalendarDay & buildCalendarMonth', () => {
  const timetable: Timetable = {
    semester: '2026-2027-1',
    startDate: '2026-09-07',
    endDate: '2027-01-17',
    courses: [
      {
        name: '操作系统',
        teacher: '王老师',
        location: '中二-1201',
        day: 4,
        start: 1,
        end: 2,
        weeks: [14],
      },
      {
        name: '计算机网络',
        teacher: '李老师',
        location: '东一东-203',
        day: 4,
        start: 5,
        end: 6,
        weeks: [14],
      },
    ],
  };

  const rawTodos: LmsTodoItem[] = [
    {
      id: 101,
      courseId: 1,
      course: '操作系统',
      courseCode: 'CS301',
      semester: '2026-2027-1',
      title: '实验三：页表管理',
      end: '2026-12-10 23:59',
      state: 'todo',
      locked: false,
    },
    {
      id: 102,
      courseId: 2,
      course: '计算机网络',
      courseCode: 'CS302',
      semester: '2026-2027-1',
      title: '路由协议作业',
      end: '2026-12-09 23:59',
      state: 'overdue',
      locked: false,
    },
  ];

  const now = new Date('2026-12-10T16:30:00+08:00');
  const todos = normalizeHomeTodos(rawTodos);
  const exams = examEntries(
    [
      {
        course: '编译原理',
        date: '2026-12-18',
        time: '2026-12-18 09:00-11:00',
        location: '主楼 B-204',
        seat: '18',
        campus: '兴庆',
      },
    ],
    now,
  );

  it('classifies empty, overdue, and combined days for all 3 schemes', () => {
    const empty = classifyCalendarDay({
      courses: [],
      todos: [],
      exams: [],
      nowStamp: now.getTime(),
    });
    expect(empty.dots).toEqual([]);
    expect(empty.badgeCount).toBe(0);
    expect(empty.tintLevel).toBe('none');

    const combined = classifyCalendarDay({
      courses: timetable.courses,
      todos: [todos[0]],
      exams,
      nowStamp: now.getTime(),
    });
    expect(combined.dots).toEqual(['course', 'todo', 'exam']);
    expect(combined.badgeCount).toBe(4);
    expect(combined.tintLevel).toBe('deadline');

    const overdue = classifyCalendarDay({
      courses: [],
      todos: [todos[1]],
      exams: [],
      nowStamp: now.getTime(),
    });
    expect(overdue.dots).toEqual(['overdue']);
    expect(overdue.tintLevel).toBe('overdue');
  });

  it('builds a Monday-first month grid with accurate real marks', () => {
    const cells = buildCalendarMonth(2026, 12, {
      now,
      timetable,
      timetableEnabled: true,
      todos,
      exams,
    });
    expect(cells[0].dateKey).toBe('2026-11-30');
    expect(cells[0].inMonth).toBe(false);
    expect(cells.length % 7).toBe(0);

    const dec10 = cells.find((c) => c.dateKey === '2026-12-10');
    expect(dec10?.isToday).toBe(true);
    expect(dec10?.marks.courseCount).toBe(2);
    expect(dec10?.marks.todoCount).toBe(1);
    expect(dec10?.marks.dots).toEqual(['course', 'todo']);

    const dec18 = cells.find((c) => c.dateKey === '2026-12-18');
    expect(dec18?.marks.dots).toEqual(['exam']);
  });
});

describe('buildSpatialDock & selectUrgentDeadline & computeSemesterProgress', () => {
  const plugins: Plugin[] = [
    makePlugin('cn.xjtu.timetable', '课程表', 'timetable', 'calendar'),
    makePlugin('cn.xjtu.campus', '畅行校园', 'campus', 'route'),
    makePlugin('cn.xjtu.lms-drive', '思源网盘', 'lmsDrive', 'hard-drive'),
    makePlugin('cn.xjtu.campus-reservations', '预约中心', 'campus', 'calendar-check'),
    makePlugin('cn.xjtu.library', '资料库', 'library', 'library'),
  ];

  it('maps enabled plugins with real counts and respects disabledPlugins', () => {
    const config = {
      ...defaultConfig(),
      disabledPlugins: ['cn.xjtu.lms-drive'],
      agentSidebarVisible: true,
    };
    const dock = buildSpatialDock(plugins, config, {
      todayCourseCount: 3,
      todoCount: 4,
      overdueTodoCount: 1,
    });
    expect(dock.map((d) => d.id)).toEqual([
      'cn.xjtu.timetable',
      'cn.xjtu.campus',
      'community',
      'cn.xjtu.campus-reservations',
      'cn.xjtu.library',
      'agent',
    ]);
    expect(dock.map((d) => d.iconKind)).toEqual([
      'timetable',
      'todo',
      'community',
      'reservations',
      'library',
      'agent',
    ]);
    expect(dock[0].badge).toBe('3');
    expect(dock[1].badge).toBe('4');
    expect(dock[1].badgeTone).toBe('danger');
  });

  it('picks the most urgent deadline and ignores ended exams', () => {
    const now = new Date('2026-12-10T16:30:00+08:00');
    const todos = normalizeHomeTodos([
      {
        id: 2,
        courseId: 1,
        course: '数理方程',
        courseCode: '',
        semester: '',
        title: '第六章作业',
        end: '2026-12-12 23:59',
        state: 'todo',
        locked: false,
      },
    ]);
    const exams = examEntries(
      [
        {
          course: '已考完',
          date: '2026-12-01',
          time: '2026-12-01 09:00-11:00',
          location: '中二',
          seat: '1',
          campus: '兴庆',
        },
        {
          course: '操作系统',
          date: '2026-12-11',
          time: '2026-12-11 09:00-11:00',
          location: '主楼 B-204',
          seat: '18',
          campus: '兴庆',
        },
      ],
      now,
    );
    const urgent = selectUrgentDeadline(todos, exams, now);
    expect(urgent?.kind).toBe('exam');
    expect(urgent?.title).toBe('操作系统（考试）');
  });

  it('computes real semester progress and returns null when timetable is missing', () => {
    const now = new Date('2026-12-10T16:30:00+08:00');
    expect(computeSemesterProgress(null, now)).toBeNull();

    const progress = computeSemesterProgress(
      {
        semester: '2026-2027-1',
        startDate: '2026-09-07',
        endDate: '2027-01-17',
        courses: [],
      },
      now,
    );
    expect(progress?.week).toBe(14);
    expect(progress?.totalWeeks).toBe(19);
    expect(progress?.percent).toBe(74);
  });
});
