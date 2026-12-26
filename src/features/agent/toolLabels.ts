export const TOOL_LABELS: Record<string, string> = {
  campus_timetable: '查询课程表',
  campus_timetable_edit: '修改课表',
  campus_academic: '教务查询',
  campus_attendance: '考勤查询',
  campus_card: '查询校园卡',
  campus_fitness: '查询体测',
  campus_classroom: '教室查询',
  campus_evaluation: '查询评教',
  campus_evaluations_submit: '提交评教',
  campus_notices: '校园通知',
  campus_lms: '思源学堂',
  campus_lms_download: '下载课程资料',
  campus_lms_submit: '提交作业',
  campus_library: '图书馆',
  campus_venues: '场馆查询',
};

export const ACTION_LABELS: Record<string, Record<string, string>> = {
  campus_timetable: { current: '查询课程表', customizations: '查看课表修改' },
  campus_academic: {
    terms: '查询学期',
    grades: '查询成绩',
    exams: '查询考试安排',
    calendar: '查询校历',
    profile: '查询学籍档案',
    courses: '查询全校课程',
  },
  campus_attendance: { streams: '查询考勤流水', records: '查询考勤' },
  campus_card: { balance: '查询校园卡', transactions: '查询校园卡流水' },
  campus_fitness: { overview: '查询体测', score: '查询体测成绩' },
  campus_classroom: { options: '查询教室选项', rooms: '查询空闲教室' },
  campus_evaluation: { list: '查询评教', preview: '生成评教预览' },
  campus_notices: { channels: '查询通知栏目', list: '读取校园通知' },
  campus_lms: {
    overview: '查询待办与课程资料',
    courses: '查询思源学堂课程',
    activities: '查询课程活动',
    activity: '查看活动详情',
    submissions: '查看作业提交',
  },
  campus_library: { floors: '查询图书馆楼层', areas: '查询图书馆区域', seats: '查询图书馆座位' },
  campus_venues: { list: '查询场馆', slots: '查询场馆时段', orders: '查询我的场馆预约' },
};

/** Approximate context windows; vendors do not expose them through /models. */
export function contextWindowFor(model: string): number {
  const name = model.toLowerCase();
  if (name.includes('gemini')) return 1_000_000;
  if (name.includes('claude')) return 200_000;
  if (name.includes('deepseek')) return 64_000;
  return 128_000;
}

export function formatTokens(value: number): string {
  return value >= 1000 ? `${(value / 1000).toFixed(1)}k` : String(value);
}
